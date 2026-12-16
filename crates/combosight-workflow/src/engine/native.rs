//! Background worker-thread workflow engine for native targets.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread::JoinHandle;

use super::{EngineState, Executor, Report, Wake};
use crate::graph::Workflow;

enum Command {
    Run { workflow: Workflow, ticket: u64 },
    StartLive { workflow: Workflow },
    Update(Workflow),
    StopLive,
    Shutdown,
}

struct Shared {
    mailbox: Mutex<Option<Report>>,
    /// Run-once commands queued or running.
    pending: AtomicUsize,
    live: AtomicBool,
    shutdown: AtomicBool,
    wake: Wake,
}

impl Shared {
    fn mailbox(&self) -> MutexGuard<'_, Option<Report>> {
        self.mailbox.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn publish(&self, mut report: Report) {
        {
            let mut slot = self.mailbox();
            // A newer report may replace an uncollected one, but not the ticket of a requested
            // run, which a caller is waiting for.
            if report.ticket.is_none()
                && let Some(previous) = slot.as_ref()
            {
                report.ticket = previous.ticket;
            }
            *slot = Some(report);
        }
        (self.wake)();
    }
}

/// Runs workflows on a worker thread. See the [module documentation](super).
///
/// Dropping the engine stops the worker after its current evaluation and waits for it.
pub struct Engine {
    commands: mpsc::Sender<Command>,
    shared: Arc<Shared>,
    tickets: u64,
    worker: Option<JoinHandle<()>>,
}

impl Engine {
    /// Starts the worker thread. `wake` is called from it whenever a report is ready.
    pub fn new(wake: Wake) -> Self {
        let (commands, receiver) = mpsc::channel();
        let shared = Arc::new(Shared {
            mailbox: Mutex::new(None),
            pending: AtomicUsize::new(0),
            live: AtomicBool::new(false),
            shutdown: AtomicBool::new(false),
            wake,
        });
        let worker = std::thread::Builder::new()
            .name("combosight-engine".into())
            .spawn({
                let shared = shared.clone();
                move || work(receiver, &shared)
            })
            .expect("the operating system can start a thread");
        Self {
            commands,
            shared,
            tickets: 0,
            worker: Some(worker),
        }
    }

    pub fn state(&self) -> EngineState {
        if self.shared.live.load(Ordering::Acquire) {
            EngineState::Live
        } else if self.shared.pending.load(Ordering::Acquire) > 0 {
            EngineState::Running
        } else {
            EngineState::Idle
        }
    }

    /// Evaluates a snapshot of `workflow` once and returns the ticket its report will carry.
    pub fn run_once(&mut self, workflow: Workflow) -> u64 {
        self.tickets += 1;
        let ticket = self.tickets;
        self.shared.pending.fetch_add(1, Ordering::AcqRel);
        self.send(Command::Run { workflow, ticket });
        ticket
    }

    /// Starts evaluating snapshots of `workflow` repeatedly, as fast as evaluation allows.
    /// Replaces an earlier live run.
    pub fn start_live(&mut self, workflow: Workflow) {
        self.shared.live.store(true, Ordering::Release);
        self.send(Command::StartLive { workflow });
    }

    /// Replaces the workflow of a live run; takes effect from the next evaluation. Does nothing
    /// when the engine is not live.
    pub fn update(&mut self, workflow: Workflow) {
        if self.shared.live.load(Ordering::Acquire) {
            self.send(Command::Update(workflow));
        }
    }

    /// Stops a live run after its current evaluation.
    pub fn stop_live(&mut self) {
        self.shared.live.store(false, Ordering::Release);
        self.send(Command::StopLive);
    }

    /// Collects the newest report that has not been collected yet. Never blocks.
    pub fn take(&self) -> Option<Report> {
        self.shared.mailbox().take()
    }

    fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::Release);
        self.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

struct Live {
    workflow: Workflow,
}

fn work(commands: mpsc::Receiver<Command>, shared: &Shared) {
    let mut executor = Executor::new();
    let mut live: Option<Live> = None;
    loop {
        if shared.shutdown.load(Ordering::Acquire) {
            return;
        }
        if live.is_some() {
            // Drain all queued commands before the next live frame so rapid `Update` calls
            // coalesce onto the latest workflow instead of evaluating every intermediate snapshot.
            loop {
                if shared.shutdown.load(Ordering::Acquire) {
                    return;
                }
                match commands.try_recv() {
                    Ok(command) => {
                        if !apply_command(command, &mut executor, &mut live, shared) {
                            return;
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => return,
                }
            }
            let Some(current) = live.as_mut() else {
                continue;
            };
            let mut report = executor.run(&current.workflow);
            report.live = true;
            // A source that ends, or a node that cannot run, stops a live run by itself.
            let finished = report.ended() || report.errored();
            if finished {
                shared.live.store(false, Ordering::Release);
                live = None;
            }
            shared.publish(report);
        } else {
            let Ok(command) = commands.recv() else {
                return;
            };
            if shared.shutdown.load(Ordering::Acquire) {
                return;
            }
            if !apply_command(command, &mut executor, &mut live, shared) {
                return;
            }
        }
    }
}

fn apply_command(
    command: Command,
    executor: &mut Executor,
    live: &mut Option<Live>,
    shared: &Shared,
) -> bool {
    match command {
        Command::Shutdown => return false,
        Command::Run { workflow, ticket } => {
            let mut report = executor.run(&workflow);
            report.ticket = Some(ticket);
            shared.publish(report);
            shared.pending.fetch_sub(1, Ordering::AcqRel);
        }
        Command::StartLive { workflow } => {
            shared.live.store(true, Ordering::Release);
            *live = Some(Live { workflow });
        }
        Command::Update(workflow) => {
            if let Some(live) = live.as_mut() {
                live.workflow = workflow;
            }
        }
        Command::StopLive => {
            shared.live.store(false, Ordering::Release);
            *live = None;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operator::ParamValue;

    #[test]
    fn a_requested_run_keeps_its_ticket_when_a_newer_report_replaces_it() {
        let shared = Shared {
            mailbox: Mutex::new(None),
            pending: AtomicUsize::new(0),
            live: AtomicBool::new(false),
            shutdown: AtomicBool::new(false),
            wake: Arc::new(|| {}),
        };
        let mut workflow = Workflow::new();
        let source = workflow.add_node("source.random", [0.0, 0.0]).unwrap();
        workflow
            .set_param(source, "width", ParamValue::Int(16))
            .unwrap();
        workflow
            .set_param(source, "height", ParamValue::Int(12))
            .unwrap();
        let mut executor = Executor::new();
        let mut requested = executor.run(&workflow);
        requested.ticket = Some(5);

        shared.publish(requested);
        shared.publish(executor.run(&workflow));

        let report = shared.mailbox().take().unwrap();
        assert_eq!(report.ticket, Some(5));
        assert_eq!(report.sequence, 2);
    }
}
