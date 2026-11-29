//! `falcon-studio` — a desktop front-end for placing SVGs on a laser bed.
//!
//! The application is a thin iced shell over the headless document model in
//! [`falcon_cam::studio`]. All geometry, bounding-box and overlap logic lives
//! there and is unit tested without a display server; this crate only owns
//! windowing, widgets and the canvas renderer.
//!
//! ```mermaid
//! flowchart LR
//!     UI[Studio app] -->|load| DOC[PlacedSvg]
//!     UI -->|drag| DOC
//!     UI -->|delete| DOC
//!     DOC -->|bounds| OVERLAP[overlapping_pairs]
//!     DOC -->|curves| CANVAS[Bed canvas]
//! ```

use std::path::PathBuf;

use falcon_cam::geometry::Curve;
use falcon_cam::studio::{documents_off_bed, overlapping_pairs, Bed, Bounds, DeviceConfig, PlacedSvg};
use falcon_cam::geometry::Vector;

use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::rule::horizontal as horizontal_rule;
use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{
    mouse, Alignment, Color, Element, Length, Point, Rectangle, Renderer, Size, Task, Theme,
};

/// Margin, in screen pixels, drawn around the bed inside the canvas.
const CANVAS_MARGIN: f32 = 24.0;

/// Smallest allowed zoom multiplier (relative to the fit-to-viewport scale).
const MIN_ZOOM: f32 = 0.2;
/// Largest allowed zoom multiplier.
const MAX_ZOOM: f32 = 20.0;
/// Multiplicative step applied by the zoom buttons.
const ZOOM_STEP: f32 = 1.25;

/// Path to the persisted device configuration.
///
/// Uses `$XDG_CONFIG_HOME/falcon-studio/device.json`, falling back to
/// `$HOME/.config/falcon-studio/device.json`.
fn config_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("falcon-studio").join("device.json")
}

/// The two sidebar tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    /// Document list and diagnostics.
    Layout,
    /// Device-level configuration.
    Settings,
}

/// The application state.
struct Studio {
    bed: Bed,
    documents: Vec<PlacedSvg>,
    selected: Option<usize>,
    /// Index of the document currently being dragged, if any.
    dragging: Option<usize>,
    /// Cursor position at the start of the current drag, in bed millimetres.
    drag_origin: Option<Vector>,
    /// Document offset at the start of the current drag.
    drag_start_offset: Option<Vector>,
    status: String,
    /// Which sidebar tab is showing.
    tab: Tab,
    /// The applied device configuration.
    config: DeviceConfig,
    /// Editable bed width, as typed by the operator.
    bed_width_input: String,
    /// Editable bed height, as typed by the operator.
    bed_height_input: String,
    /// Editable G-code header, as typed by the operator.
    header_input: String,
    /// Editable G-code footer, as typed by the operator.
    footer_input: String,
    /// Zoom multiplier relative to the fit-to-viewport scale.
    zoom: f32,
    /// Screen-space pan offset in pixels.
    pan: Vector,
    /// Screen position where the current pan drag began.
    pan_drag_origin: Option<Point>,
    /// Pan offset at the start of the current pan drag.
    pan_drag_start: Option<Vector>,
}

impl Default for Studio {
    fn default() -> Self {
        let config = DeviceConfig::load_or_default(&config_path());
        Self {
            bed: config.bed(),
            documents: Vec::new(),
            selected: None,
            dragging: None,
            drag_origin: None,
            drag_start_offset: None,
            status: "Load an SVG to begin.".to_owned(),
            tab: Tab::Layout,
            bed_width_input: format!("{:.0}", config.bed_width),
            bed_height_input: format!("{:.0}", config.bed_height),
            header_input: config.header.clone(),
            footer_input: config.footer.clone(),
            config,
            zoom: 1.0,
            pan: Vector::zero(),
            pan_drag_origin: None,
            pan_drag_start: None,
        }
    }
}

#[derive(Debug, Clone)]
enum Message {
    /// Open the file picker and load the chosen SVGs.
    OpenFiles,
    /// Load SVGs from the given paths.
    FilesChosen(Vec<PathBuf>),
    /// Remove the document at this index.
    Delete(usize),
    /// Select the document at this index.
    Select(usize),
    /// Centre the document at this index on the bed.
    Center(usize),
    /// A canvas interaction happened.
    Canvas(CanvasMessage),
    /// Switch the sidebar tab.
    SelectTab(Tab),
    /// The bed width field changed.
    BedWidthChanged(String),
    /// The bed height field changed.
    BedHeightChanged(String),
    /// The header field changed.
    HeaderChanged(String),
    /// The footer field changed.
    FooterChanged(String),
    /// Apply the edited configuration.
    ApplyConfig,
    /// Restore the configuration to its defaults.
    ResetConfig,
    /// Zoom the view in by one step.
    ZoomIn,
    /// Zoom the view out by one step.
    ZoomOut,
    /// Reset zoom and pan to the fit-to-viewport view.
    ResetView,
}

/// Messages produced by the bed canvas.
#[derive(Debug, Clone)]
enum CanvasMessage {
    /// The pointer moved to this bed-space position.
    PointerMoved(Vector),
    /// The primary button was pressed at this bed-space position.
    Pressed(Vector),
    /// The primary button was released.
    Released,
    /// The scroll wheel moved by this many lines (positive = zoom in) at this
    /// screen position, which is kept fixed while zooming.
    Scrolled(f32, Point),
    /// A pan drag started at this screen position.
    PanStarted(Point),
    /// A pan drag moved to this screen position.
    PanMoved(Point),
    /// A pan drag ended.
    PanEnded,
}

fn main() -> iced::Result {
    iced::application(Studio::default, Studio::update, Studio::view)
        .title("Falcon Studio")
        .theme(Theme::Dark)
        .window_size(Size::new(1180.0, 780.0))
        .run()
}

impl Studio {
    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::OpenFiles => Task::perform(pick_files(), Message::FilesChosen),
            Message::FilesChosen(paths) => {
                self.load_paths(paths);
                Task::none()
            }
            Message::Delete(index) => {
                if index < self.documents.len() {
                    let removed = self.documents.remove(index);
                    self.status = format!("Removed '{}'.", removed.name);
                    self.selected = None;
                    self.dragging = None;
                }
                Task::none()
            }
            Message::Select(index) => {
                self.selected = Some(index);
                Task::none()
            }
            Message::Center(index) => {
                if let Some(document) = self.documents.get_mut(index) {
                    let center = self.bed.bounds().center();
                    document.center_on(center);
                    self.status = format!("Centred '{}'.", document.name);
                }
                Task::none()
            }
            Message::Canvas(canvas_message) => {
                self.handle_canvas(canvas_message);
                Task::none()
            }
            Message::SelectTab(tab) => {
                self.tab = tab;
                Task::none()
            }
            Message::BedWidthChanged(value) => {
                self.bed_width_input = value;
                Task::none()
            }
            Message::BedHeightChanged(value) => {
                self.bed_height_input = value;
                Task::none()
            }
            Message::HeaderChanged(value) => {
                self.header_input = value;
                Task::none()
            }
            Message::FooterChanged(value) => {
                self.footer_input = value;
                Task::none()
            }
            Message::ApplyConfig => {
                self.apply_config();
                Task::none()
            }
            Message::ResetConfig => {
                self.config = DeviceConfig::default();
                self.bed = self.config.bed();
                self.sync_config_inputs();
                self.persist_config();
                self.status = "Configuration reset to defaults.".to_owned();
                Task::none()
            }
            Message::ZoomIn => {
                self.zoom_by(ZOOM_STEP, None);
                Task::none()
            }
            Message::ZoomOut => {
                self.zoom_by(1.0 / ZOOM_STEP, None);
                Task::none()
            }
            Message::ResetView => {
                self.zoom = 1.0;
                self.pan = Vector::zero();
                self.status = "View reset.".to_owned();
                Task::none()
            }
        }
    }

    /// Multiply the zoom by `factor`, clamped to the allowed range.
    ///
    /// When `anchor` (a screen position) is supplied, the pan offset is
    /// adjusted so the point under the cursor stays put; otherwise the zoom is
    /// anchored on the viewport centre.
    fn zoom_by(&mut self, factor: f32, anchor: Option<Point>) {
        let previous = self.zoom;
        let next = (self.zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
        if (next - previous).abs() < f32::EPSILON {
            return;
        }

        if let Some(anchor) = anchor {
            // The view scales about the viewport centre, so the anchor's
            // offset from that centre grows by the zoom ratio. Compensate with
            // pan so the anchor's screen position is unchanged.
            let ratio = next / previous;
            self.pan = Vector::new(
                anchor.x as f64 + (self.pan.x - anchor.x as f64) * ratio as f64,
                anchor.y as f64 + (self.pan.y - anchor.y as f64) * ratio as f64,
            );
        }

        self.zoom = next;
        self.status = format!("Zoom: {:.0}%", self.zoom * 100.0);
    }

    /// Copy the applied configuration back into the editable fields.
    fn sync_config_inputs(&mut self) {
        self.bed_width_input = format!("{:.0}", self.config.bed_width);
        self.bed_height_input = format!("{:.0}", self.config.bed_height);
        self.header_input = self.config.header.clone();
        self.footer_input = self.config.footer.clone();
    }

    /// Validate and apply the edited configuration.
    ///
    /// The bed size is only changed when both dimensions parse to positive
    /// numbers; the header and footer are always taken from the fields.
    fn apply_config(&mut self) {
        let width = self.bed_width_input.trim().parse::<f64>();
        let height = self.bed_height_input.trim().parse::<f64>();

        let (Ok(width), Ok(height)) = (width, height) else {
            self.status = "Bed size must be two positive numbers.".to_owned();
            return;
        };

        if !self.config.set_bed_size(width, height) {
            self.status = "Bed size must be two positive numbers.".to_owned();
            return;
        }

        self.config.header = self.header_input.clone();
        self.config.footer = self.footer_input.clone();
        self.bed = self.config.bed();

        self.persist_config();

        let header_count = self.config.header_lines().len();
        let footer_count = self.config.footer_lines().len();
        self.status = format!(
            "Applied: bed {:.0} × {:.0} mm, {} header / {} footer line(s).",
            self.config.bed_width, self.config.bed_height, header_count, footer_count
        );
    }

    /// Write the current configuration to disk, reporting failures in the
    /// status line.
    fn persist_config(&mut self) {
        if let Err(error) = self.config.save(&config_path()) {
            self.status = format!("Could not save configuration: {error}");
        }
    }

    fn handle_canvas(&mut self, message: CanvasMessage) {
        match message {
            CanvasMessage::Pressed(position) => {
                // Topmost document wins, so iterate in reverse.
                let hit = self
                    .documents
                    .iter()
                    .enumerate()
                    .rev()
                    .find(|(_, document)| document.bounds().contains(position))
                    .map(|(index, _)| index);

                if let Some(index) = hit {
                    self.selected = Some(index);
                    self.dragging = Some(index);
                    self.drag_origin = Some(position);
                    self.drag_start_offset = Some(self.documents[index].offset);
                } else {
                    self.selected = None;
                }
            }
            CanvasMessage::PointerMoved(position) => {
                if let (Some(index), Some(origin), Some(start_offset)) = (
                    self.dragging,
                    self.drag_origin,
                    self.drag_start_offset,
                ) {
                    let delta = position - origin;
                    if let Some(document) = self.documents.get_mut(index) {
                        document.offset = start_offset + delta;
                    }
                }
            }
            CanvasMessage::Released => {
                if let Some(index) = self.dragging.take() {
                    if let Some(document) = self.documents.get(index) {
                        let bounds = document.bounds();
                        self.status = format!(
                            "'{}' at ({:.1}, {:.1}) mm",
                            document.name, bounds.min_x, bounds.min_y
                        );
                    }
                }
                self.drag_origin = None;
                self.drag_start_offset = None;
            }
            CanvasMessage::Scrolled(lines, anchor) => {
                // Each wheel line is a fixed multiplicative step.
                let factor = ZOOM_STEP.powf(lines);
                self.zoom_by(factor, Some(anchor));
            }
            CanvasMessage::PanStarted(position) => {
                self.pan_drag_origin = Some(position);
                self.pan_drag_start = Some(self.pan);
            }
            CanvasMessage::PanMoved(position) => {
                if let (Some(origin), Some(start)) = (self.pan_drag_origin, self.pan_drag_start) {
                    let delta = Vector::new(
                        (position.x - origin.x) as f64,
                        (position.y - origin.y) as f64,
                    );
                    self.pan = start + delta;
                }
            }
            CanvasMessage::PanEnded => {
                self.pan_drag_origin = None;
                self.pan_drag_start = None;
            }
        }
    }

    fn load_paths(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }

        let mut loaded = 0;
        let mut failures = Vec::new();

        for path in paths {
            let name = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_else(|| "untitled".to_owned());

            match std::fs::read_to_string(&path) {
                Ok(svg) => match PlacedSvg::from_svg(name.clone(), &svg, &self.bed) {
                    Some(document) => {
                        self.documents.push(document);
                        loaded += 1;
                    }
                    None => failures.push(format!("{name} (no drawable geometry)")),
                },
                Err(error) => failures.push(format!("{name} ({error})")),
            }
        }

        self.status = if failures.is_empty() {
            format!("Loaded {loaded} SVG(s).")
        } else {
            format!("Loaded {loaded} SVG(s); skipped: {}", failures.join(", "))
        };
    }

    fn view(&self) -> Element<'_, Message> {
        let sidebar = self.view_sidebar();
        let canvas = self.view_canvas();

        row![
            container(sidebar)
                .width(Length::Fixed(300.0))
                .height(Length::Fill)
                .padding(12),
            container(canvas)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(12),
        ]
        .into()
    }

    fn view_sidebar(&self) -> Element<'_, Message> {
        let tabs = row![
            button("Layout")
                .on_press(Message::SelectTab(Tab::Layout))
                .width(Length::Fill),
            button("Settings")
                .on_press(Message::SelectTab(Tab::Settings))
                .width(Length::Fill),
        ]
        .spacing(4);

        let body = match self.tab {
            Tab::Layout => self.view_layout_tab(),
            Tab::Settings => self.view_settings_tab(),
        };

        column![
            tabs,
            Space::new().height(8),
            horizontal_rule(1),
            Space::new().height(8),
            body,
        ]
        .spacing(2)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_layout_tab(&self) -> Element<'_, Message> {
        let overlaps = overlapping_pairs(&self.documents);
        let off_bed = documents_off_bed(&self.documents, &self.bed);

        let mut items: Vec<Element<'_, Message>> = Vec::new();
        items.push(
            text(format!(
                "Bed: {:.0} × {:.0} mm",
                self.bed.width, self.bed.height
            ))
            .size(14)
            .into(),
        );
        items.push(Space::new().height(8).into());
        items.push(
            row![
                button("Zoom −")
                    .on_press(Message::ZoomOut)
                    .width(Length::Fill),
                button("Reset view")
                    .on_press(Message::ResetView)
                    .width(Length::Fill),
                button("Zoom +")
                    .on_press(Message::ZoomIn)
                    .width(Length::Fill),
            ]
            .spacing(4)
            .into(),
        );
        items.push(Space::new().height(4).into());
        items.push(
            text(format!("Zoom: {:.0}%", self.zoom * 100.0))
                .size(12)
                .into(),
        );
        items.push(Space::new().height(8).into());
        items.push(
            button("Load SVG…")
                .on_press(Message::OpenFiles)
                .width(Length::Fill)
                .into(),
        );
        items.push(Space::new().height(12).into());
        items.push(horizontal_rule(1).into());
        items.push(Space::new().height(8).into());

        if self.documents.is_empty() {
            items.push(text("No documents loaded.").size(13).into());
        } else {
            for (index, document) in self.documents.iter().enumerate() {
                let bounds = document.bounds();
                let is_selected = self.selected == Some(index);
                let has_overlap = overlaps
                    .iter()
                    .any(|overlap| overlap.first == index || overlap.second == index);
                let is_off_bed = off_bed.contains(&index);

                let mut flags = Vec::new();
                if has_overlap {
                    flags.push("overlap");
                }
                if is_off_bed {
                    flags.push("off bed");
                }
                let flag_text = if flags.is_empty() {
                    String::new()
                } else {
                    format!("  [{}]", flags.join(", "))
                };

                let label = format!(
                    "{}. {}{}\n   {:.1} × {:.1} mm at ({:.1}, {:.1})",
                    index + 1,
                    document.name,
                    flag_text,
                    bounds.width(),
                    bounds.height(),
                    bounds.min_x,
                    bounds.min_y,
                );

                let marker = if is_selected { "▶ " } else { "   " };
                let mut entry: Vec<Element<'_, Message>> = vec![
                    button(text(format!("{marker}{label}")).size(12))
                        .on_press(Message::Select(index))
                        .width(Length::Fill)
                        .into(),
                    button("Centre")
                        .on_press(Message::Center(index))
                        .into(),
                    button("Delete")
                        .on_press(Message::Delete(index))
                        .into(),
                ];
                entry.push(Space::new().width(4).into());

                items.push(
                    row(entry)
                        .spacing(4)
                        .align_y(Alignment::Center)
                        .into(),
                );
                items.push(Space::new().height(4).into());
            }
        }

        items.push(Space::new().height(12).into());
        items.push(horizontal_rule(1).into());
        items.push(Space::new().height(8).into());

        // Diagnostics summary.
        if overlaps.is_empty() {
            items.push(text("No overlapping paths.").size(12).into());
        } else {
            items.push(
                text(format!("{} overlapping pair(s):", overlaps.len()))
                    .size(12)
                    .into(),
            );
            for overlap in &overlaps {
                items.push(
                    text(format!(
                        "  • {} ↔ {}",
                        self.documents[overlap.first].name,
                        self.documents[overlap.second].name
                    ))
                    .size(12)
                    .into(),
                );
            }
        }

        if !off_bed.is_empty() {
            items.push(Space::new().height(6).into());
            items.push(
                text(format!("{} document(s) outside the bed.", off_bed.len()))
                    .size(12)
                    .into(),
            );
        }

        items.push(Space::new().height(12).into());
        items.push(horizontal_rule(1).into());
        items.push(Space::new().height(8).into());
        items.push(text(&self.status).size(12).into());

        scrollable(column(items).spacing(2).width(Length::Fill))
            .height(Length::Fill)
            .into()
    }

    fn view_settings_tab(&self) -> Element<'_, Message> {
        let items: Vec<Element<'_, Message>> = vec![
            text("Device").size(14).into(),
            Space::new().height(8).into(),
            text("Bed width (mm)").size(12).into(),
            text_input("400", &self.bed_width_input)
                .on_input(Message::BedWidthChanged)
                .width(Length::Fill)
                .into(),
            Space::new().height(6).into(),
            text("Bed height (mm)").size(12).into(),
            text_input("400", &self.bed_height_input)
                .on_input(Message::BedHeightChanged)
                .width(Length::Fill)
                .into(),
            Space::new().height(12).into(),
            horizontal_rule(1).into(),
            Space::new().height(8).into(),
            text("G-code header").size(12).into(),
            text_input("; header lines…", &self.header_input)
                .on_input(Message::HeaderChanged)
                .width(Length::Fill)
                .into(),
            Space::new().height(6).into(),
            text("G-code footer").size(12).into(),
            text_input("; footer lines…", &self.footer_input)
                .on_input(Message::FooterChanged)
                .width(Length::Fill)
                .into(),
            Space::new().height(12).into(),
            row![
                button("Apply")
                    .on_press(Message::ApplyConfig)
                    .width(Length::Fill),
                button("Reset")
                    .on_press(Message::ResetConfig)
                    .width(Length::Fill),
            ]
            .spacing(4)
            .into(),
            Space::new().height(12).into(),
            horizontal_rule(1).into(),
            Space::new().height(8).into(),
            text(&self.status).size(12).into(),
        ];

        scrollable(column(items).spacing(2).width(Length::Fill))
            .height(Length::Fill)
            .into()
    }

    fn view_canvas(&self) -> Element<'_, Message> {
        Canvas::new(BedCanvas {
            bed: self.bed,
            documents: &self.documents,
            selected: self.selected,
            zoom: self.zoom,
            pan: self.pan,
            panning: self.pan_drag_origin.is_some(),
        })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

/// The bed canvas program.
struct BedCanvas<'a> {
    bed: Bed,
    documents: &'a [PlacedSvg],
    selected: Option<usize>,
    /// Zoom multiplier relative to the fit-to-viewport scale.
    zoom: f32,
    /// Screen-space pan offset in pixels.
    pan: Vector,
    /// Whether a pan drag is currently in progress.
    panning: bool,
}

impl BedCanvas<'_> {
    /// The screen rectangle the bed occupies when fit to the viewport,
    /// preserving aspect ratio and ignoring zoom/pan.
    fn fit_rect(&self, bounds: Rectangle) -> Rectangle {
        let available_width = (bounds.width - 2.0 * CANVAS_MARGIN).max(1.0);
        let available_height = (bounds.height - 2.0 * CANVAS_MARGIN).max(1.0);

        let scale = (available_width / self.bed.width as f32)
            .min(available_height / self.bed.height as f32);

        let width = self.bed.width as f32 * scale;
        let height = self.bed.height as f32 * scale;

        Rectangle {
            x: bounds.x + (bounds.width - width) / 2.0,
            y: bounds.y + (bounds.height - height) / 2.0,
            width,
            height,
        }
    }

    /// The screen rectangle the bed occupies after applying zoom (about the
    /// viewport centre) and the pan offset.
    fn bed_rect(&self, bounds: Rectangle) -> Rectangle {
        let fit = self.fit_rect(bounds);
        let width = fit.width * self.zoom;
        let height = fit.height * self.zoom;

        // Zoom about the viewport centre, then apply the pan offset.
        let center_x = bounds.x + bounds.width / 2.0;
        let center_y = bounds.y + bounds.height / 2.0;
        let fit_center_x = fit.x + fit.width / 2.0;
        let fit_center_y = fit.y + fit.height / 2.0;

        Rectangle {
            x: center_x + (fit_center_x - center_x) * self.zoom + self.pan.x as f32,
            y: center_y + (fit_center_y - center_y) * self.zoom + self.pan.y as f32,
            width,
            height,
        }
    }

    /// Convert a bed-space point (millimetres) to a screen point.
    fn to_screen(&self, bed_rect: Rectangle, point: Vector) -> Point {
        let scale_x = bed_rect.width / self.bed.width as f32;
        let scale_y = bed_rect.height / self.bed.height as f32;
        Point::new(
            bed_rect.x + point.x as f32 * scale_x,
            // Bed `y` grows away from the operator; screen `y` grows downward.
            bed_rect.y + bed_rect.height - point.y as f32 * scale_y,
        )
    }

    /// Convert a screen point to bed-space millimetres.
    fn to_bed(&self, bed_rect: Rectangle, point: Point) -> Vector {
        let scale_x = bed_rect.width / self.bed.width as f32;
        let scale_y = bed_rect.height / self.bed.height as f32;
        Vector::new(
            ((point.x - bed_rect.x) / scale_x) as f64,
            ((bed_rect.y + bed_rect.height - point.y) / scale_y) as f64,
        )
    }
}

impl canvas::Program<Message> for BedCanvas<'_> {
    type State = ();

    fn update(
        &self,
        _state: &mut <Self as canvas::Program<Message>>::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        let bed_rect = self.bed_rect(bounds);

        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let position = cursor.position_in(bounds)?;
                let bed_position = self.to_bed(bed_rect, position);
                Some(canvas::Action::publish(Message::Canvas(
                    CanvasMessage::Pressed(bed_position),
                )))
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                Some(canvas::Action::publish(Message::Canvas(
                    CanvasMessage::Released,
                )))
            }
            canvas::Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Middle | mouse::Button::Right,
            )) => {
                let position = cursor.position_in(bounds)?;
                Some(canvas::Action::publish(Message::Canvas(
                    CanvasMessage::PanStarted(position),
                )))
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Middle | mouse::Button::Right,
            )) => Some(canvas::Action::publish(Message::Canvas(
                CanvasMessage::PanEnded,
            ))),
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let position = cursor.position_in(bounds)?;
                // While a pan drag is active, publish the raw screen position so
                // the app can translate the view; otherwise report bed space.
                let message = if self.panning {
                    CanvasMessage::PanMoved(position)
                } else {
                    CanvasMessage::PointerMoved(self.to_bed(bed_rect, position))
                };
                Some(canvas::Action::publish(Message::Canvas(message)))
            }
            canvas::Event::Mouse(mouse::Event::WheelScrolled { delta }) => {
                let lines = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 50.0,
                };
                // Anchor the zoom on the cursor so the point under the pointer
                // stays fixed; fall back to the viewport centre if the cursor
                // is outside the canvas.
                let anchor = cursor
                    .position_in(bounds)
                    .unwrap_or_else(|| Point::new(bounds.width / 2.0, bounds.height / 2.0));
                Some(canvas::Action::publish(Message::Canvas(
                    CanvasMessage::Scrolled(lines, anchor),
                )))
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &<Self as canvas::Program<Message>>::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let bed_rect = self.bed_rect(bounds);
        let mut frame = Frame::new(renderer, bounds.size());

        // Bed surface.
        let bed_path = Path::rectangle(
            Point::new(bed_rect.x, bed_rect.y),
            Size::new(bed_rect.width, bed_rect.height),
        );
        frame.fill(&bed_path, Color::from_rgb(0.11, 0.12, 0.14));
        frame.stroke(
            &bed_path,
            Stroke::default()
                .with_color(Color::from_rgb(0.35, 0.38, 0.42))
                .with_width(1.5),
        );

        // 50 mm grid.
        let grid_color = Color::from_rgba(1.0, 1.0, 1.0, 0.07);
        let mut x = 50.0;
        while x < self.bed.width {
            let top = self.to_screen(bed_rect, Vector::new(x, self.bed.height));
            let bottom = self.to_screen(bed_rect, Vector::new(x, 0.0));
            frame.stroke(
                &Path::line(top, bottom),
                Stroke::default().with_color(grid_color).with_width(1.0),
            );
            x += 50.0;
        }
        let mut y = 50.0;
        while y < self.bed.height {
            let left = self.to_screen(bed_rect, Vector::new(0.0, y));
            let right = self.to_screen(bed_rect, Vector::new(self.bed.width, y));
            frame.stroke(
                &Path::line(left, right),
                Stroke::default().with_color(grid_color).with_width(1.0),
            );
            y += 50.0;
        }

        // Documents.
        for (index, document) in self.documents.iter().enumerate() {
            let is_selected = self.selected == Some(index);
            let is_off_bed = !document.is_on_bed(&self.bed);

            let stroke_color = if is_off_bed {
                Color::from_rgb(0.95, 0.45, 0.35)
            } else if is_selected {
                Color::from_rgb(0.40, 0.85, 0.65)
            } else {
                Color::from_rgb(0.72, 0.78, 0.86)
            };

            // Draw each curve as a polyline in bed space.
            for bed_curve in document.bed_space_curves() {
                const SEGMENTS: usize = 48;
                let mut builder = canvas::path::Builder::new();
                let first = self.to_screen(bed_rect, bed_curve.point(0.0));
                builder.move_to(first);
                for step in 1..=SEGMENTS {
                    let t = step as f64 / SEGMENTS as f64;
                    builder.line_to(self.to_screen(bed_rect, bed_curve.point(t)));
                }
                let path = builder.build();
                frame.stroke(
                    &path,
                    Stroke::default()
                        .with_color(stroke_color)
                        .with_width(if is_selected { 1.8 } else { 1.2 }),
                );
            }

            // Bounding box, so placement is legible even for sparse art.
            let bounds = document.bounds();
            let top_left = self.to_screen(bed_rect, Vector::new(bounds.min_x, bounds.max_y));
            let bottom_right = self.to_screen(bed_rect, Vector::new(bounds.max_x, bounds.min_y));
            let box_path = Path::rectangle(
                top_left,
                Size::new(
                    (bottom_right.x - top_left.x).max(1.0),
                    (bottom_right.y - top_left.y).max(1.0),
                ),
            );
            frame.stroke(
                &box_path,
                Stroke::default()
                    .with_color(Color::from_rgba(
                        stroke_color.r,
                        stroke_color.g,
                        stroke_color.b,
                        if is_selected { 0.55 } else { 0.22 },
                    ))
                    .with_width(1.0),
            );
        }

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _state: &<Self as canvas::Program<Message>>::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        let Some(position) = cursor.position_in(bounds) else {
            return mouse::Interaction::default();
        };
        let bed_position = self.to_bed(self.bed_rect(bounds), position);
        if self
            .documents
            .iter()
            .any(|document| document.bounds().contains(bed_position))
        {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::default()
        }
    }
}

/// Open a native file picker for SVG files.
async fn pick_files() -> Vec<PathBuf> {
    rfd::AsyncFileDialog::new()
        .add_filter("SVG", &["svg"])
        .set_title("Load SVG")
        .pick_files()
        .await
        .map(|handles| handles.into_iter().map(|handle| handle.path().to_path_buf()).collect())
        .unwrap_or_default()
}

/// Convenience so `Bounds::contains` reads naturally in the UI code.
trait BoundsExt {
    fn contains(&self, point: Vector) -> bool;
}

impl BoundsExt for Bounds {
    fn contains(&self, point: Vector) -> bool {
        point.x >= self.min_x
            && point.x <= self.max_x
            && point.y >= self.min_y
            && point.y <= self.max_y
    }
}

/// Silence the unused-import warning for `Curve` when only `bed_space_curves`
/// is used; the trait is required for `point()` on the borrowed curve.
#[allow(dead_code)]
fn _assert_curve_in_scope(curve: &dyn Curve) -> Vector {
    curve.point(0.0)
}
