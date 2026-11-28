//! Headless document model for the `falcon-studio` desktop application.
//!
//! The studio UI is a thin shell over this module: everything that can be
//! reasoned about without a window — the print bed, the placed SVG documents,
//! their bounding boxes, and overlap detection — lives here so it can be unit
//! tested without a display server.
//!
//! ```mermaid
//! flowchart LR
//!     BED[Bed] --> DOC[PlacedSvg]
//!     DOC --> BOUNDS[Bounds]
//!     DOC --> CURVES[Vec<Box<dyn Curve>>]
//!     BED --> OVERLAP[overlapping_pairs]
//! ```
//!
//! Coordinates are millimetres in bed space: the origin is the front-left
//! corner of the bed, `x` grows to the right and `y` grows away from the
//! operator. This matches the G-code emitted by [`crate::compiler`], where the
//! SVG's flipped `y` axis has already been normalised by the parser.

use crate::geometry::{Curve, Vector};
use crate::svg_parser::parse_string;

/// An axis-aligned bounding box in bed space (millimetres).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl Bounds {
    /// Build a bounding box from two opposite corners, normalising the order.
    pub fn from_corners(a: Vector, b: Vector) -> Self {
        Self {
            min_x: a.x.min(b.x),
            min_y: a.y.min(b.y),
            max_x: a.x.max(b.x),
            max_y: a.y.max(b.y),
        }
    }

    /// The bounding box of a set of curves, or `None` when the set is empty.
    ///
    /// Each curve is sampled at its endpoints plus a number of interior points
    /// so that bulging Bézier control polygons and arcs are covered.
    pub fn of_curves(curves: &[Box<dyn Curve>]) -> Option<Self> {
        const INTERIOR_SAMPLES: usize = 16;

        let mut bounds: Option<Self> = None;
        for curve in curves {
            for i in 0..=INTERIOR_SAMPLES {
                let t = i as f64 / INTERIOR_SAMPLES as f64;
                let point = curve.point(t);
                bounds = Some(match bounds {
                    None => Self {
                        min_x: point.x,
                        min_y: point.y,
                        max_x: point.x,
                        max_y: point.y,
                    },
                    Some(current) => Self {
                        min_x: current.min_x.min(point.x),
                        min_y: current.min_y.min(point.y),
                        max_x: current.max_x.max(point.x),
                        max_y: current.max_y.max(point.y),
                    },
                });
            }
        }
        bounds
    }

    pub fn width(&self) -> f64 {
        self.max_x - self.min_x
    }

    pub fn height(&self) -> f64 {
        self.max_y - self.min_y
    }

    pub fn center(&self) -> Vector {
        Vector::new(
            (self.min_x + self.max_x) / 2.0,
            (self.min_y + self.max_y) / 2.0,
        )
    }

    /// Translate the box by `(dx, dy)`.
    pub fn translated(&self, dx: f64, dy: f64) -> Self {
        Self {
            min_x: self.min_x + dx,
            min_y: self.min_y + dy,
            max_x: self.max_x + dx,
            max_y: self.max_y + dy,
        }
    }

    /// True when the two boxes share any area.
    ///
    /// Touching edges do not count as an overlap: the comparison is strict, so
    /// two documents placed flush against each other are accepted.
    pub fn intersects(&self, other: &Self) -> bool {
        self.min_x < other.max_x
            && other.min_x < self.max_x
            && self.min_y < other.max_y
            && other.min_y < self.max_y
    }

    /// True when this box lies entirely inside `container`.
    pub fn is_contained_by(&self, container: &Self) -> bool {
        self.min_x >= container.min_x
            && self.min_y >= container.min_y
            && self.max_x <= container.max_x
            && self.max_y <= container.max_y
    }
}

/// A print bed, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bed {
    pub width: f64,
    pub height: f64,
}

impl Bed {
    pub fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// The bed's area as a [`Bounds`] anchored at the origin.
    pub fn bounds(&self) -> Bounds {
        Bounds {
            min_x: 0.0,
            min_y: 0.0,
            max_x: self.width,
            max_y: self.height,
        }
    }
}

impl Default for Bed {
    /// A 400 × 400 mm bed, matching the common diode-laser work area.
    fn default() -> Self {
        Self::new(400.0, 400.0)
    }
}

/// An SVG document placed on the bed.
///
/// `dyn Curve` is neither `Clone` nor `Debug`, so this type implements `Debug`
/// by hand and is moved rather than cloned.
pub struct PlacedSvg {
    /// Display name, normally the file stem.
    pub name: String,
    /// The parsed geometry, in the SVG's own coordinate space.
    pub curves: Vec<Box<dyn Curve>>,
    /// Bounding box of `curves`, in the SVG's own coordinate space.
    pub local_bounds: Bounds,
    /// Offset applied to `curves` to position them on the bed.
    pub offset: Vector,
}

impl std::fmt::Debug for PlacedSvg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlacedSvg")
            .field("name", &self.name)
            .field("curve_count", &self.curves.len())
            .field("local_bounds", &self.local_bounds)
            .field("offset", &self.offset)
            .finish()
    }
}

impl PlacedSvg {
    /// Parse an SVG and place it so its bounding box is centred on the bed.
    ///
    /// Returns `None` when the document contains no drawable geometry.
    pub fn from_svg(name: impl Into<String>, svg: &str, bed: &Bed) -> Option<Self> {
        let curves = parse_string(svg, true, None, false).ok()?;
        let local_bounds = Bounds::of_curves(&curves)?;
        let bed_center = bed.bounds().center();
        let offset = bed_center - local_bounds.center();
        Some(Self {
            name: name.into(),
            curves,
            local_bounds,
            offset,
        })
    }

    /// The document's bounding box in bed space.
    pub fn bounds(&self) -> Bounds {
        self.local_bounds
            .translated(self.offset.x, self.offset.y)
    }

    /// Move the document so its bounding box is centred on `center`.
    pub fn center_on(&mut self, center: Vector) {
        self.offset = center - self.local_bounds.center();
    }

    /// Move the document by `(dx, dy)` millimetres.
    pub fn translate(&mut self, dx: f64, dy: f64) {
        self.offset = self.offset + Vector::new(dx, dy);
    }

    /// True when the document's bounding box lies entirely on the bed.
    pub fn is_on_bed(&self, bed: &Bed) -> bool {
        self.bounds().is_contained_by(&bed.bounds())
    }

    /// The document's curves, translated into bed space.
    pub fn bed_space_curves(&self) -> Vec<BedSpaceCurve<'_>> {
        self.curves
            .iter()
            .map(|curve| BedSpaceCurve {
                curve: curve.as_ref(),
                offset: self.offset,
            })
            .collect()
    }
}

/// A borrowed curve plus the offset that maps it into bed space.
///
/// Used by the renderer so it never has to clone geometry.
pub struct BedSpaceCurve<'a> {
    pub curve: &'a dyn Curve,
    pub offset: Vector,
}

impl BedSpaceCurve<'_> {
    /// Sample the curve at `t`, in bed space.
    pub fn point(&self, t: f64) -> Vector {
        self.curve.point(t) + self.offset
    }
}

/// A pair of documents whose bounding boxes overlap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overlap {
    /// Index into the document list of the first document.
    pub first: usize,
    /// Index into the document list of the second document.
    pub second: usize,
}

/// Find every pair of documents whose bounding boxes overlap.
///
/// The result is ordered by `(first, second)` with `first < second`, so it is
/// stable and easy to assert on in tests.
pub fn overlapping_pairs(documents: &[PlacedSvg]) -> Vec<Overlap> {
    let mut overlaps = Vec::new();
    for first in 0..documents.len() {
        for second in (first + 1)..documents.len() {
            if documents[first].bounds().intersects(&documents[second].bounds()) {
                overlaps.push(Overlap { first, second });
            }
        }
    }
    overlaps
}

/// Indices of documents that fall (partly) outside the bed.
pub fn documents_off_bed(documents: &[PlacedSvg], bed: &Bed) -> Vec<usize> {
    documents
        .iter()
        .enumerate()
        .filter(|(_, document)| !document.is_on_bed(bed))
        .map(|(index, _)| index)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal SVG with a single 10 × 10 mm square.
    const SQUARE_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">
        <path d="M 0 0 L 10 0 L 10 10 L 0 10 Z" />
    </svg>"#;

    /// A minimal SVG with a single 20 × 5 mm rectangle.
    const RECT_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 5">
        <path d="M 0 0 L 20 0 L 20 5 L 0 5 Z" />
    </svg>"#;

    fn square(bed: &Bed) -> PlacedSvg {
        PlacedSvg::from_svg("square", SQUARE_SVG, bed).expect("square should parse")
    }

    fn rect(bed: &Bed) -> PlacedSvg {
        PlacedSvg::from_svg("rect", RECT_SVG, bed).expect("rect should parse")
    }

    #[test]
    fn bounds_from_corners_normalises_order() {
        let bounds = Bounds::from_corners(Vector::new(10.0, 20.0), Vector::new(0.0, 5.0));
        assert_eq!(bounds.min_x, 0.0);
        assert_eq!(bounds.min_y, 5.0);
        assert_eq!(bounds.max_x, 10.0);
        assert_eq!(bounds.max_y, 20.0);
        assert_eq!(bounds.width(), 10.0);
        assert_eq!(bounds.height(), 15.0);
    }

    #[test]
    fn bounds_of_empty_curve_set_is_none() {
        assert_eq!(Bounds::of_curves(&[]), None);
    }

    #[test]
    fn bounds_of_curves_covers_the_square() {
        let bed = Bed::default();
        let document = square(&bed);
        let bounds = document.local_bounds;
        assert!((bounds.width() - 10.0).abs() < 1e-6, "width {}", bounds.width());
        assert!((bounds.height() - 10.0).abs() < 1e-6, "height {}", bounds.height());
    }

    #[test]
    fn new_document_is_centred_on_the_bed() {
        let bed = Bed::new(400.0, 400.0);
        let document = square(&bed);
        let center = document.bounds().center();
        assert!((center.x - 200.0).abs() < 1e-6, "x {}", center.x);
        assert!((center.y - 200.0).abs() < 1e-6, "y {}", center.y);
        assert!(document.is_on_bed(&bed));
    }

    #[test]
    fn translate_moves_the_bounds() {
        let bed = Bed::default();
        let mut document = square(&bed);
        let before = document.bounds();
        document.translate(15.0, -25.0);
        let after = document.bounds();
        assert!((after.min_x - (before.min_x + 15.0)).abs() < 1e-6);
        assert!((after.min_y - (before.min_y - 25.0)).abs() < 1e-6);
    }

    #[test]
    fn center_on_places_the_centre_exactly() {
        let bed = Bed::default();
        let mut document = square(&bed);
        document.center_on(Vector::new(50.0, 60.0));
        let center = document.bounds().center();
        assert!((center.x - 50.0).abs() < 1e-6);
        assert!((center.y - 60.0).abs() < 1e-6);
    }

    #[test]
    fn touching_edges_do_not_overlap() {
        let a = Bounds {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 10.0,
            max_y: 10.0,
        };
        let b = Bounds {
            min_x: 10.0,
            min_y: 0.0,
            max_x: 20.0,
            max_y: 10.0,
        };
        assert!(!a.intersects(&b));
        assert!(!b.intersects(&a));
    }

    #[test]
    fn shared_area_overlaps() {
        let a = Bounds {
            min_x: 0.0,
            min_y: 0.0,
            max_x: 10.0,
            max_y: 10.0,
        };
        let b = Bounds {
            min_x: 9.0,
            min_y: 9.0,
            max_x: 20.0,
            max_y: 20.0,
        };
        assert!(a.intersects(&b));
    }

    #[test]
    fn two_centred_documents_overlap() {
        let bed = Bed::default();
        let documents = vec![square(&bed), rect(&bed)];
        let overlaps = overlapping_pairs(&documents);
        assert_eq!(overlaps, vec![Overlap { first: 0, second: 1 }]);
    }

    #[test]
    fn separated_documents_do_not_overlap() {
        let bed = Bed::default();
        let mut first = square(&bed);
        let mut second = square(&bed);
        first.center_on(Vector::new(50.0, 50.0));
        second.center_on(Vector::new(300.0, 300.0));
        assert!(overlapping_pairs(&[first, second]).is_empty());
    }

    #[test]
    fn overlap_pairs_are_ordered_and_complete() {
        let bed = Bed::default();
        let documents = vec![square(&bed), square(&bed), square(&bed)];
        let overlaps = overlapping_pairs(&documents);
        assert_eq!(
            overlaps,
            vec![
                Overlap { first: 0, second: 1 },
                Overlap { first: 0, second: 2 },
                Overlap { first: 1, second: 2 },
            ]
        );
    }

    #[test]
    fn documents_off_bed_are_reported() {
        let bed = Bed::new(100.0, 100.0);
        let mut inside = square(&bed);
        inside.center_on(Vector::new(50.0, 50.0));
        let mut outside = square(&bed);
        outside.center_on(Vector::new(500.0, 500.0));

        assert_eq!(documents_off_bed(&[inside, outside], &bed), vec![1]);
    }

    #[test]
    fn bed_space_curves_apply_the_offset() {
        let bed = Bed::default();
        let mut document = square(&bed);
        document.center_on(Vector::new(100.0, 100.0));

        let curves = document.bed_space_curves();
        assert!(!curves.is_empty());

        let first = &curves[0];
        let local = first.curve.point(0.0);
        let placed = first.point(0.0);
        assert!((placed.x - (local.x + document.offset.x)).abs() < 1e-9);
        assert!((placed.y - (local.y + document.offset.y)).abs() < 1e-9);
    }

    #[test]
    fn empty_svg_yields_no_document() {
        let bed = Bed::default();
        let empty = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"></svg>"#;
        assert!(PlacedSvg::from_svg("empty", empty, &bed).is_none());
    }

    #[test]
    fn malformed_svg_yields_no_document() {
        let bed = Bed::default();
        assert!(PlacedSvg::from_svg("bad", "<svg><path", &bed).is_none());
    }
}
