//! The look of the application: a shadcn Mira style in both dark and light neutral themes, with
//! egui's UI transition animations disabled.
//!
//! Mira favors compact density, crisp 1 px borders, subtle elevation shadows, and moderate corner
//! rounding. Colors follow shadcn's neutral palette, with monochrome high-contrast primary actions
//! and semantic status and port hues tuned separately for dark and light surfaces.

use std::sync::atomic::{AtomicU8, Ordering};

use egui::epaint::Shadow;
use egui::style::ScrollAnimation;
use egui::{Color32, Context, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Vec2};

/// The active color scheme, encoded for [`ThemeMode::current`].
static THEME: AtomicU8 = AtomicU8::new(ThemeMode::Dark as u8);

/// The color schemes the interface offers.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

impl ThemeMode {
    /// Parses a configuration value (`"dark"` or `"light"`, case-insensitive).
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }

    /// Resolves an optional configuration value, falling back to [`Self::Dark`].
    pub fn from_config(value: Option<&str>) -> Self {
        value.and_then(Self::parse).unwrap_or_default()
    }

    /// The theme currently displayed by the interface.
    pub fn current() -> Self {
        match THEME.load(Ordering::Relaxed) {
            1 => Self::Light,
            _ => Self::Dark,
        }
    }

    /// Updates the process-wide theme read by [`palette`].
    pub fn set(self) {
        THEME.store(self as u8, Ordering::Relaxed);
    }

    /// The other theme mode.
    pub fn toggled(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    /// The value written to `settings.toml`.
    pub fn config_name(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn egui_theme(self) -> egui::Theme {
        match self {
            Self::Dark => egui::Theme::Dark,
            Self::Light => egui::Theme::Light,
        }
    }

    pub fn winit_theme(self) -> winit::window::Theme {
        match self {
            Self::Dark => winit::window::Theme::Dark,
            Self::Light => winit::window::Theme::Light,
        }
    }
}

/// The normal and interaction colors for a workflow port type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PortColors {
    pub normal: Color32,
    pub disconnected: Color32,
    pub hover_halo: Color32,
    pub wire_glow: Color32,
}

/// Semantic colors and shadows for one [`ThemeMode`].
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// The canvas behind the nodes (`--background`).
    pub canvas: Color32,
    /// Side panels, the toolbar, and the status bar (`--sidebar`).
    pub panel: Color32,
    /// Cards and secondary buttons sitting on a panel (`--card`).
    pub surface: Color32,
    /// A surface or outline control under the pointer (`--accent`).
    pub surface_hover: Color32,
    /// Inset fill for form inputs and recessed controls (`--input`).
    pub input_bg: Color32,
    /// Floating surfaces such as modals, menus, and popovers (`--popover`).
    pub popover: Color32,
    /// Subdued track fill for segmented tabs and off-state switches (`--muted`).
    pub muted: Color32,
    /// The recessed fill of a disabled control.
    pub control_disabled_fill: Color32,
    /// A node's header.
    pub node_header: Color32,
    /// A node's body.
    pub node_body: Color32,
    /// Hairlines between panels, cards, and sections (`--border`).
    pub border: Color32,
    /// The outline of an enabled outline control or input (`--input`).
    pub control_border: Color32,
    /// The outline of a hovered secondary control.
    pub control_border_hover: Color32,
    /// Focus ring and active outline (`--ring`).
    pub ring: Color32,
    /// The grid dots on the canvas.
    pub grid: Color32,
    /// The subdued stroke for wires unrelated to the current selection.
    pub wire_muted: Color32,
    /// Scrim painted behind modal dialogs.
    pub modal_backdrop: Color32,

    /// Primary text (`--foreground`).
    pub text: Color32,
    /// Secondary text (`--muted-foreground`).
    pub text_dim: Color32,
    /// Tertiary text and placeholders.
    pub text_faint: Color32,
    /// Text and icons on a disabled control.
    pub on_control_disabled: Color32,
    /// Text color used where the result of an agent action is displayed.
    #[allow(dead_code)]
    pub text_result: Color32,
    /// A color used only to calculate text width and never painted directly.
    pub measurement_text: Color32,

    /// Monochrome primary action and selection emphasis (`--primary`).
    pub accent: Color32,
    /// [`Self::accent`] under the pointer.
    pub accent_hover: Color32,
    /// [`Self::accent`] while pressed.
    pub accent_pressed: Color32,
    /// The track of a switch that is on.
    pub accent_track: Color32,
    /// A dimmed [`Self::accent`], for outlines that must not compete with the primary emphasis.
    pub accent_dim: Color32,
    /// The fill behind selected text and menu items.
    pub accent_selection: Color32,
    /// Fill behind user chat messages and highlighted content.
    #[allow(dead_code)]
    pub accent_tint: Color32,
    /// A faint wash over large preview areas such as marquee selection or file drop targets.
    pub accent_wash: Color32,
    /// Text and icons on top of [`Self::accent`] (`--primary-foreground`).
    pub on_accent: Color32,

    /// A successful status.
    pub ok: Color32,
    /// A status that needs attention.
    pub warning: Color32,
    /// A failed status (`--destructive`).
    pub error: Color32,
    /// A running status.
    pub live: Color32,

    /// A subdued background for warning statuses.
    pub warning_wash: Color32,
    /// A subdued background for errors.
    pub error_wash: Color32,
    /// A subdued background for destructive/live actions.
    pub live_fill: Color32,
    /// A hovered background for destructive/live actions.
    pub live_fill_hover: Color32,
    /// Border around destructive/live actions.
    pub live_border: Color32,
    /// The halo around a valid port candidate.
    pub ok_port_halo: Color32,

    pub port_image: PortColors,
    pub port_point_cloud: PortColors,
    pub port_table: PortColors,
    pub port_metrics: PortColors,
    pub port_any: PortColors,

    pub window_shadow: Shadow,
    pub popup_shadow: Shadow,
    pub node_shadow: Shadow,
    pub selected_node_shadow: Shadow,
}

impl Palette {
    /// Returns the static palette for `mode`.
    pub const fn for_mode(mode: ThemeMode) -> &'static Self {
        match mode {
            ThemeMode::Dark => &DARK,
            ThemeMode::Light => &LIGHT,
        }
    }

    /// Port accent colors by [`combosight_workflow::PortType`].
    pub const fn port_colors(&self, kind: combosight_workflow::PortType) -> PortColors {
        match kind {
            combosight_workflow::PortType::Image => self.port_image,
            combosight_workflow::PortType::PointCloud => self.port_point_cloud,
            combosight_workflow::PortType::Table => self.port_table,
            combosight_workflow::PortType::Metrics => self.port_metrics,
            combosight_workflow::PortType::Any => self.port_any,
        }
    }
}

/// Opacity used by egui when a native control is disabled.
pub const CONTROL_DISABLED_ALPHA: f32 = 0.5;
/// The neutral tint used by image controls that should preserve source pixels.
pub const IMAGE_TINT: Color32 = Color32::WHITE;
/// A fully transparent fill used by open paths.
pub const TRANSPARENT: Color32 = Color32::TRANSPARENT;
/// Fixed dark background for media viewports (2D image and 3D point-cloud canvases) so image
/// contrast and point-cloud readability do not wash out in light mode.
pub const VIEWPORT_BG: Color32 = DARK.canvas;
/// Subtle checkerboard tile behind transparent image pixels inside a dark media viewport.
pub const VIEWPORT_CHECKER_TILE: Color32 = Color32::from_rgba_unmultiplied_const(255, 255, 255, 8);
/// Fill inside an image ROI overlay painted on a media viewport.
pub const VIEWPORT_ROI_FILL: Color32 = Color32::from_rgba_unmultiplied_const(43, 127, 255, 42);
/// Border of an image ROI overlay painted on a media viewport.
pub const VIEWPORT_ROI_STROKE: Color32 = Color32::from_rgb(43, 127, 255);
/// Stroke and label color for image annotations painted on a media viewport.
pub const VIEWPORT_ANNOTATION: Color32 = DARK.warning;

/// Compact Mira corner radius for small elements such as checkboxes and badges (`rounded-sm`).
pub const RADIUS_SM: CornerRadius = CornerRadius::same(4);
/// Compact Mira corner radius for buttons, inputs, and menu items (`rounded-md`).
pub const RADIUS_MD: CornerRadius = CornerRadius::same(6);
/// Compact Mira corner radius for cards, popovers, menus, and workflow nodes (`rounded-lg`).
pub const RADIUS_LG: CornerRadius = CornerRadius::same(8);
/// Compact Mira corner radius for modal dialogs (`rounded-xl`).
pub const RADIUS_XL: CornerRadius = CornerRadius::same(10);

/// shadcn Neutral dark palette.
pub const DARK: Palette = Palette {
    canvas: Color32::from_rgb(10, 10, 10),
    panel: Color32::from_rgb(20, 20, 20),
    surface: Color32::from_rgb(28, 28, 28),
    surface_hover: Color32::from_rgb(38, 38, 38),
    input_bg: Color32::from_rgb(23, 23, 23),
    popover: Color32::from_rgb(23, 23, 23),
    muted: Color32::from_rgb(38, 38, 38),
    control_disabled_fill: Color32::from_rgb(23, 23, 23),
    node_header: Color32::from_rgb(31, 31, 31),
    node_body: Color32::from_rgb(23, 23, 23),
    border: Color32::from_rgb(41, 41, 41),
    control_border: Color32::from_rgb(54, 54, 54),
    control_border_hover: Color32::from_rgb(74, 74, 74),
    ring: Color32::from_rgb(115, 115, 115),
    grid: Color32::from_rgb(38, 38, 38),
    wire_muted: Color32::from_rgba_unmultiplied_const(115, 115, 115, 180),
    modal_backdrop: Color32::from_rgba_unmultiplied_const(0, 0, 0, 178),

    text: Color32::from_rgb(250, 250, 250),
    text_dim: Color32::from_rgb(161, 161, 161),
    text_faint: Color32::from_rgb(115, 115, 115),
    on_control_disabled: Color32::from_rgb(82, 82, 82),
    text_result: Color32::from_rgb(161, 161, 161),
    measurement_text: Color32::from_rgb(250, 250, 250),

    accent: Color32::from_rgb(229, 229, 229),
    accent_hover: Color32::from_rgb(212, 212, 212),
    accent_pressed: Color32::from_rgb(189, 189, 189),
    accent_track: Color32::from_rgb(229, 229, 229),
    accent_dim: Color32::from_rgba_unmultiplied_const(229, 229, 229, 153),
    accent_selection: Color32::from_rgba_unmultiplied_const(229, 229, 229, 56),
    accent_tint: Color32::from_rgb(38, 38, 38),
    accent_wash: Color32::from_rgba_unmultiplied_const(229, 229, 229, 20),
    on_accent: Color32::from_rgb(23, 23, 23),

    ok: Color32::from_rgb(0, 188, 125),
    warning: Color32::from_rgb(255, 185, 0),
    error: Color32::from_rgb(255, 100, 103),
    live: Color32::from_rgb(255, 100, 103),

    warning_wash: Color32::from_rgba_unmultiplied_const(255, 185, 0, 28),
    error_wash: Color32::from_rgba_unmultiplied_const(255, 100, 103, 30),
    live_fill: Color32::from_rgba_unmultiplied_const(255, 100, 103, 46),
    live_fill_hover: Color32::from_rgba_unmultiplied_const(255, 100, 103, 72),
    live_border: Color32::from_rgba_unmultiplied_const(255, 100, 103, 76),
    ok_port_halo: Color32::from_rgba_unmultiplied_const(0, 188, 125, 56),

    port_image: PortColors {
        normal: Color32::from_rgb(43, 127, 255),
        disconnected: Color32::from_rgba_unmultiplied_const(43, 127, 255, 145),
        hover_halo: Color32::from_rgba_unmultiplied_const(43, 127, 255, 56),
        wire_glow: Color32::from_rgba_unmultiplied_const(43, 127, 255, 64),
    },
    port_point_cloud: PortColors {
        normal: Color32::from_rgb(194, 122, 255),
        disconnected: Color32::from_rgba_unmultiplied_const(194, 122, 255, 145),
        hover_halo: Color32::from_rgba_unmultiplied_const(194, 122, 255, 56),
        wire_glow: Color32::from_rgba_unmultiplied_const(194, 122, 255, 64),
    },
    port_table: PortColors {
        normal: Color32::from_rgb(0, 184, 219),
        disconnected: Color32::from_rgba_unmultiplied_const(0, 184, 219, 145),
        hover_halo: Color32::from_rgba_unmultiplied_const(0, 184, 219, 56),
        wire_glow: Color32::from_rgba_unmultiplied_const(0, 184, 219, 64),
    },
    port_metrics: PortColors {
        normal: Color32::from_rgb(0, 188, 125),
        disconnected: Color32::from_rgba_unmultiplied_const(0, 188, 125, 145),
        hover_halo: Color32::from_rgba_unmultiplied_const(0, 188, 125, 56),
        wire_glow: Color32::from_rgba_unmultiplied_const(0, 188, 125, 64),
    },
    port_any: PortColors {
        normal: Color32::from_rgb(161, 161, 161),
        disconnected: Color32::from_rgba_unmultiplied_const(161, 161, 161, 145),
        hover_halo: Color32::from_rgba_unmultiplied_const(161, 161, 161, 56),
        wire_glow: Color32::from_rgba_unmultiplied_const(161, 161, 161, 64),
    },

    window_shadow: Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_rgba_unmultiplied_const(0, 0, 0, 110),
    },
    popup_shadow: Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_rgba_unmultiplied_const(0, 0, 0, 100),
    },
    node_shadow: Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_rgba_unmultiplied_const(0, 0, 0, 96),
    },
    selected_node_shadow: Shadow {
        offset: [0, 6],
        blur: 22,
        spread: 0,
        color: Color32::from_rgba_unmultiplied_const(0, 0, 0, 130),
    },
};

/// shadcn Neutral light palette.
pub const LIGHT: Palette = Palette {
    canvas: Color32::from_rgb(245, 245, 245),
    panel: Color32::from_rgb(250, 250, 250),
    surface: Color32::from_rgb(255, 255, 255),
    surface_hover: Color32::from_rgb(242, 242, 242),
    input_bg: Color32::from_rgb(255, 255, 255),
    popover: Color32::from_rgb(255, 255, 255),
    muted: Color32::from_rgb(238, 238, 238),
    control_disabled_fill: Color32::from_rgb(245, 245, 245),
    node_header: Color32::from_rgb(250, 250, 250),
    node_body: Color32::from_rgb(255, 255, 255),
    border: Color32::from_rgb(229, 229, 229),
    control_border: Color32::from_rgb(220, 220, 220),
    control_border_hover: Color32::from_rgb(196, 196, 196),
    ring: Color32::from_rgb(161, 161, 161),
    grid: Color32::from_rgb(212, 212, 212),
    wire_muted: Color32::from_rgba_unmultiplied_const(161, 161, 161, 210),
    modal_backdrop: Color32::from_rgba_unmultiplied_const(0, 0, 0, 115),

    text: Color32::from_rgb(10, 10, 10),
    text_dim: Color32::from_rgb(115, 115, 115),
    text_faint: Color32::from_rgb(161, 161, 161),
    on_control_disabled: Color32::from_rgb(163, 163, 163),
    text_result: Color32::from_rgb(82, 82, 82),
    measurement_text: Color32::from_rgb(10, 10, 10),

    accent: Color32::from_rgb(23, 23, 23),
    accent_hover: Color32::from_rgb(56, 56, 56),
    accent_pressed: Color32::from_rgb(77, 77, 77),
    accent_track: Color32::from_rgb(23, 23, 23),
    accent_dim: Color32::from_rgba_unmultiplied_const(23, 23, 23, 140),
    accent_selection: Color32::from_rgba_unmultiplied_const(23, 23, 23, 36),
    accent_tint: Color32::from_rgb(239, 239, 239),
    accent_wash: Color32::from_rgba_unmultiplied_const(23, 23, 23, 16),
    on_accent: Color32::from_rgb(250, 250, 250),

    ok: Color32::from_rgb(0, 130, 54),
    warning: Color32::from_rgb(166, 95, 0),
    error: Color32::from_rgb(231, 0, 11),
    live: Color32::from_rgb(231, 0, 11),

    warning_wash: Color32::from_rgba_unmultiplied_const(245, 158, 11, 28),
    error_wash: Color32::from_rgba_unmultiplied_const(231, 0, 11, 22),
    live_fill: Color32::from_rgba_unmultiplied_const(231, 0, 11, 26),
    live_fill_hover: Color32::from_rgba_unmultiplied_const(231, 0, 11, 48),
    live_border: Color32::from_rgba_unmultiplied_const(231, 0, 11, 64),
    ok_port_halo: Color32::from_rgba_unmultiplied_const(0, 130, 54, 46),

    port_image: PortColors {
        normal: Color32::from_rgb(21, 93, 252),
        disconnected: Color32::from_rgba_unmultiplied_const(21, 93, 252, 145),
        hover_halo: Color32::from_rgba_unmultiplied_const(21, 93, 252, 46),
        wire_glow: Color32::from_rgba_unmultiplied_const(21, 93, 252, 52),
    },
    port_point_cloud: PortColors {
        normal: Color32::from_rgb(152, 16, 250),
        disconnected: Color32::from_rgba_unmultiplied_const(152, 16, 250, 145),
        hover_halo: Color32::from_rgba_unmultiplied_const(152, 16, 250, 46),
        wire_glow: Color32::from_rgba_unmultiplied_const(152, 16, 250, 52),
    },
    port_table: PortColors {
        normal: Color32::from_rgb(0, 117, 149),
        disconnected: Color32::from_rgba_unmultiplied_const(0, 117, 149, 145),
        hover_halo: Color32::from_rgba_unmultiplied_const(0, 117, 149, 46),
        wire_glow: Color32::from_rgba_unmultiplied_const(0, 117, 149, 52),
    },
    port_metrics: PortColors {
        normal: Color32::from_rgb(0, 130, 54),
        disconnected: Color32::from_rgba_unmultiplied_const(0, 130, 54, 145),
        hover_halo: Color32::from_rgba_unmultiplied_const(0, 130, 54, 46),
        wire_glow: Color32::from_rgba_unmultiplied_const(0, 130, 54, 52),
    },
    port_any: PortColors {
        normal: Color32::from_rgb(115, 115, 115),
        disconnected: Color32::from_rgba_unmultiplied_const(115, 115, 115, 145),
        hover_halo: Color32::from_rgba_unmultiplied_const(115, 115, 115, 46),
        wire_glow: Color32::from_rgba_unmultiplied_const(115, 115, 115, 52),
    },

    window_shadow: Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_rgba_unmultiplied_const(0, 0, 0, 28),
    },
    popup_shadow: Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: Color32::from_rgba_unmultiplied_const(0, 0, 0, 22),
    },
    node_shadow: Shadow {
        offset: [0, 2],
        blur: 8,
        spread: 0,
        color: Color32::from_rgba_unmultiplied_const(0, 0, 0, 18),
    },
    selected_node_shadow: Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_rgba_unmultiplied_const(0, 0, 0, 32),
    },
};

/// The active [`Palette`] for [`ThemeMode::current`].
pub fn palette() -> &'static Palette {
    Palette::for_mode(ThemeMode::current())
}

/// Port accent colors for [`ThemeMode::current`].
pub fn port_colors(kind: combosight_workflow::PortType) -> PortColors {
    palette().port_colors(kind)
}

/// Configures both dark and light shadcn Mira styles on `context`, disables egui animations, and
/// activates [`ThemeMode::current`]. Call once when the context is created.
pub fn apply(context: &Context) {
    context.style_mut_of(egui::Theme::Dark, |style| {
        configure_style(style, ThemeMode::Dark, &DARK);
    });
    context.style_mut_of(egui::Theme::Light, |style| {
        configure_style(style, ThemeMode::Light, &LIGHT);
    });
    context.set_theme(ThemeMode::current().egui_theme());
}

/// Switches both the process-wide palette and `context`'s active egui theme to `mode`.
pub fn set_mode(context: &Context, mode: ThemeMode) {
    mode.set();
    context.set_theme(mode.egui_theme());
}

/// A stroke `width` points wide. Takes an `f32` so a float literal at the call site is not
/// ambiguous.
pub fn stroke(width: f32, color: Color32) -> Stroke {
    Stroke::new(width, color)
}

fn configure_style(style: &mut egui::Style, mode: ThemeMode, p: &Palette) {
    style.text_styles = [
        (
            TextStyle::Heading,
            FontId::new(15.0, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(12.5, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(12.5, FontFamily::Proportional),
        ),
        (
            TextStyle::Small,
            FontId::new(11.0, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(12.0, FontFamily::Monospace),
        ),
    ]
    .into();

    style.animation_time = 0.0;
    style.scroll_animation = ScrollAnimation::none();

    style.spacing.item_spacing = Vec2::new(6.0, 5.0);
    style.spacing.button_padding = Vec2::new(10.0, 4.0);
    style.spacing.interact_size = Vec2::new(32.0, 26.0);
    style.spacing.window_margin = Margin::same(12);
    style.spacing.menu_margin = Margin::same(4);
    style.spacing.combo_width = 96.0;
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.floating_width = 4.0;
    style.spacing.scroll.floating_allocated_width = 10.0;
    style.interaction.selectable_labels = true;

    let visuals = &mut style.visuals;
    visuals.dark_mode = mode == ThemeMode::Dark;
    visuals.override_text_color = Some(p.text);
    visuals.weak_text_color = Some(p.text_faint);
    visuals.panel_fill = p.panel;
    visuals.window_fill = p.popover;
    visuals.extreme_bg_color = p.input_bg;
    visuals.faint_bg_color = p.surface;
    visuals.text_edit_bg_color = Some(p.input_bg);
    visuals.code.bg_color = p.muted;
    visuals.code.stroke = stroke(1.0, p.border);
    visuals.code.text_color = None;
    visuals.code.corner_radius = RADIUS_SM;
    visuals.code.margin = Margin::symmetric(4, 2);
    visuals.grid.striped = false;
    visuals.table.striped = false;
    visuals.warn_fg_color = p.warning;
    visuals.error_fg_color = p.error;
    visuals.disabled_alpha = CONTROL_DISABLED_ALPHA;
    visuals.window_stroke = stroke(1.0, p.border);
    visuals.window_corner_radius = RADIUS_LG;
    visuals.menu_corner_radius = RADIUS_LG;
    visuals.window_shadow = p.window_shadow;
    visuals.popup_shadow = p.popup_shadow;
    visuals.hyperlink_color = p.text;
    visuals.selection.bg_fill = p.accent_selection;
    visuals.selection.stroke = stroke(1.0, p.text);
    visuals.slider_trailing_fill = true;

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = p.panel;
    widgets.noninteractive.weak_bg_fill = p.panel;
    widgets.noninteractive.bg_stroke = stroke(1.0, p.border);
    widgets.noninteractive.fg_stroke = stroke(1.0, p.text_dim);
    widgets.noninteractive.corner_radius = RADIUS_MD;

    widgets.inactive.bg_fill = p.surface;
    widgets.inactive.weak_bg_fill = p.surface;
    widgets.inactive.bg_stroke = stroke(1.0, p.control_border);
    widgets.inactive.fg_stroke = stroke(1.0, p.text);
    widgets.inactive.corner_radius = RADIUS_MD;

    widgets.hovered.bg_fill = p.surface_hover;
    widgets.hovered.weak_bg_fill = p.surface_hover;
    widgets.hovered.bg_stroke = stroke(1.0, p.control_border_hover);
    widgets.hovered.fg_stroke = stroke(1.2, p.text);
    widgets.hovered.corner_radius = RADIUS_MD;
    widgets.hovered.expansion = 0.0;

    widgets.active.bg_fill = p.surface_hover;
    widgets.active.weak_bg_fill = p.surface_hover;
    widgets.active.bg_stroke = stroke(1.0, p.ring);
    widgets.active.fg_stroke = stroke(1.2, p.text);
    widgets.active.corner_radius = RADIUS_MD;
    widgets.active.expansion = 0.0;

    widgets.open.bg_fill = p.surface_hover;
    widgets.open.weak_bg_fill = p.surface_hover;
    widgets.open.bg_stroke = stroke(1.0, p.ring);
    widgets.open.fg_stroke = stroke(1.0, p.text);
    widgets.open.corner_radius = RADIUS_MD;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_mode_parses_and_toggles() {
        assert_eq!(ThemeMode::parse("dark"), Some(ThemeMode::Dark));
        assert_eq!(ThemeMode::parse("LIGHT"), Some(ThemeMode::Light));
        assert_eq!(ThemeMode::parse("unknown"), None);
        assert_eq!(ThemeMode::from_config(None), ThemeMode::Dark);
        assert_eq!(ThemeMode::from_config(Some("light")), ThemeMode::Light);
        assert_eq!(ThemeMode::Dark.toggled(), ThemeMode::Light);
        assert_eq!(ThemeMode::Light.toggled(), ThemeMode::Dark);
        assert_eq!(ThemeMode::Dark.config_name(), "dark");
        assert_eq!(ThemeMode::Light.config_name(), "light");
    }

    #[test]
    fn apply_disables_animations_and_configures_both_themes() {
        let context = Context::default();
        apply(&context);

        let dark = context.style_of(egui::Theme::Dark);
        let light = context.style_of(egui::Theme::Light);

        assert_eq!(dark.animation_time, 0.0);
        assert_eq!(light.animation_time, 0.0);
        assert_eq!(dark.scroll_animation, ScrollAnimation::none());
        assert_eq!(light.scroll_animation, ScrollAnimation::none());

        assert!(dark.visuals.dark_mode);
        assert!(!light.visuals.dark_mode);
        assert_eq!(dark.visuals.panel_fill, DARK.panel);
        assert_eq!(light.visuals.panel_fill, LIGHT.panel);
        assert_ne!(dark.visuals.panel_fill, light.visuals.panel_fill);
    }
}
