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
use falcon_cam::studio::{documents_off_bed, overlapping_pairs, Bed, Bounds, PlacedSvg};
use falcon_cam::geometry::Vector;

use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::rule::horizontal as horizontal_rule;
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{
    mouse, Alignment, Color, Element, Length, Point, Rectangle, Renderer, Size, Task, Theme,
};

/// Margin, in screen pixels, drawn around the bed inside the canvas.
const CANVAS_MARGIN: f32 = 24.0;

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
}

impl Default for Studio {
    fn default() -> Self {
        Self {
            bed: Bed::default(),
            documents: Vec::new(),
            selected: None,
            dragging: None,
            drag_origin: None,
            drag_start_offset: None,
            status: "Load an SVG to begin.".to_owned(),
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

    fn view_canvas(&self) -> Element<'_, Message> {
        Canvas::new(BedCanvas {
            bed: self.bed,
            documents: &self.documents,
            selected: self.selected,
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
}

impl BedCanvas<'_> {
    /// The screen rectangle the bed occupies, preserving aspect ratio.
    fn bed_rect(&self, bounds: Rectangle) -> Rectangle {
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
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let position = cursor.position_in(bounds)?;
                let bed_position = self.to_bed(bed_rect, position);
                Some(canvas::Action::publish(Message::Canvas(
                    CanvasMessage::PointerMoved(bed_position),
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
