//! Single-threaded workflow engine for WebAssembly, where OS threads are unavailable.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use super::{EngineState, Executor, Report, Wake};
use crate::graph::Workflow;

struct State {
    executor: Executor,
    mailbox: Option<Report>,
    live_workflow: Option<Workflow>,
}

/// Runs workflows on the UI thread in WebAssembly.
///
/// Single runs evaluate immediately; live runs step once per [`take`](Self::take) so the browser
/// event loop stays responsive between frames.
pub struct Engine {
    state: Mutex<State>,
    live: AtomicBool,
    tickets: u64,
    wake: Wake,
}

impl Engine {
    pub fn new(wake: Wake) -> Self {
        Self {
            state: Mutex::new(State {
                executor: Executor::new(),
                mailbox: None,
                live_workflow: None,
            }),
            live: AtomicBool::new(false),
            tickets: 0,
            wake,
        }
    }

    pub fn state(&self) -> EngineState {
        if self.live.load(Ordering::Acquire) {
            EngineState::Live
        } else {
            EngineState::Idle
        }
    }

    pub fn run_once(&mut self, workflow: Workflow) -> u64 {
        self.tickets += 1;
        let ticket = self.tickets;
        {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let mut report = state.executor.run(&workflow);
            report.ticket = Some(ticket);
            state.mailbox = Some(report);
        }
        (self.wake)();
        ticket
    }

    pub fn start_live(&mut self, workflow: Workflow) {
        {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.live_workflow = Some(workflow);
        }
        self.live.store(true, Ordering::Release);
        (self.wake)();
    }

    pub fn update(&mut self, workflow: Workflow) {
        if self.live.load(Ordering::Acquire) {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.live_workflow = Some(workflow);
        }
    }

    pub fn stop_live(&mut self) {
        self.live.store(false, Ordering::Release);
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.live_workflow = None;
    }

    pub fn take(&self) -> Option<Report> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(report) = state.mailbox.take() {
            return Some(report);
        }
        if !self.live.load(Ordering::Acquire) {
            return None;
        }
        let workflow = state.live_workflow.clone()?;
        let mut report = state.executor.run(&workflow);
        report.live = true;
        if report.ended() || report.errored() {
            self.live.store(false, Ordering::Release);
            state.live_workflow = None;
        }
        Some(report)
    }
}
