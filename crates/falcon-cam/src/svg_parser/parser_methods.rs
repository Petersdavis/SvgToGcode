//! SVG document parsing, ported from
//! `svg_to_gcode/svg_parser/_parser_methods.py`.
//!
//! Uses [`roxmltree`] for XML parsing. The recursive `parse_root` walks the SVG
//! element tree, accumulating inherited transformations and visibility, and
//! converts each `<path>` element into geometry curves.
//!
//! Note: `<image>` elements (raster images) are not yet handled; the Python
//! implementation depends on Pillow for rasterization, which is out of scope for
//! this core-logic port.

use crate::geometry::Curve;
use crate::svg_parser::path::Path;
use crate::svg_parser::transformation::Transformation;

/// A parsed viewBox: `x`, `y`, `width`, `height`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Check whether an element has a given key/value either as an attribute or in
/// its `style` attribute.
fn has_style(node: roxmltree::Node, key: &str, value: &str) -> bool {
    if node.attribute(key) == Some(value) {
        return true;
    }
    if let Some(style) = node.attribute("style") {
        return style.contains(&format!("{key}:{value}"));
    }
    false
}

/// Build the transformation that converts SVG coordinates (top-left origin,
/// +Y down) into a Cartesian system (bottom-left origin, +Y up).
pub fn add_viewbox_transformation(
    transformation: Option<&Transformation>,
    transform_origin: bool,
    viewbox: ViewBox,
) -> Transformation {
    let mut up_transformation = Transformation::new();

    if transform_origin {
        up_transformation.add_translation(0.0, viewbox.height);
        up_transformation.add_scale(1.0, Some(-1.0));

        if viewbox.x != 0.0 || viewbox.y != 0.0 {
            up_transformation.add_translation(-viewbox.x, -viewbox.y);
        }
    }

    if let Some(transformation) = transformation {
        up_transformation.extend(transformation);
    }

    up_transformation
}

/// Extract the `viewBox` attribute from the root element, if present.
pub fn get_view_box(root: roxmltree::Node) -> Option<ViewBox> {
    let root_vwbox = root.attribute("viewBox")?;
    let numbers: Vec<f64> = root_vwbox
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f64>().ok())
        .collect();
    if numbers.len() < 4 {
        return None;
    }
    Some(ViewBox {
        x: numbers[0],
        y: numbers[1],
        width: numbers[2],
        height: numbers[3],
    })
}

/// Parse a numeric attribute that may carry a unit suffix (e.g. `"452mm"`).
fn parse_length(value: &str) -> f64 {
    let trimmed: String = value
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-' || *c == '+')
        .collect();
    trimmed.parse::<f64>().unwrap_or(0.0)
}

/// Recursively parse an SVG element tree into geometry curves.
///
/// The root itself is not drawn; only its descendants are.
pub fn parse_root(
    root: roxmltree::Node,
    transform_origin: bool,
    viewbox: Option<ViewBox>,
    draw_hidden: bool,
    visible_root: bool,
    root_transformation: Option<&Transformation>,
) -> Vec<Box<dyn Curve>> {
    let viewbox = viewbox.unwrap_or_else(|| {
        get_view_box(root).unwrap_or_else(|| {
            let width = root.attribute("width").map(parse_length).unwrap_or(0.0);
            let height = root.attribute("height").map(parse_length).unwrap_or(0.0);
            ViewBox {
                x: 0.0,
                y: 0.0,
                width,
                height,
            }
        })
    });

    let mut curves: Vec<Box<dyn Curve>> = Vec::new();

    for element in root.children().filter(|n| n.is_element()) {
        // `display: none` cannot be overridden by inheritance; skip entirely.
        let display = has_style(element, "display", "none");
        if display || element.tag_name().name() == "defs" {
            continue;
        }

        let mut transformation = root_transformation.cloned();

        if let Some(transform) = element.attribute("transform") {
            let t = transformation.get_or_insert_with(Transformation::new);
            t.add_transform(transform);
        }

        // Visibility: hidden/collapse unless explicitly visible.
        let mut visible = visible_root
            && !(has_style(element, "visibility", "hidden")
                || has_style(element, "visibility", "collapse"));
        visible = visible || has_style(element, "visibility", "visible");

        if (draw_hidden || visible) && element.tag_name().name() == "path" {
            if let Some(d) = element.attribute("d") {
                let path_transformation =
                    add_viewbox_transformation(transformation.as_ref(), transform_origin, viewbox);
                let path = Path::new(d, path_transformation);
                curves.extend(path.curves);
            }
            // `<image>` elements are intentionally not handled yet.
        }

        // Recurse into children.
        curves.extend(parse_root(
            element,
            transform_origin,
            Some(viewbox),
            draw_hidden,
            visible,
            transformation.as_ref(),
        ));
    }

    curves
}

/// Parse an SVG string into geometry curves.
pub fn parse_string(
    svg_string: &str,
    transform_origin: bool,
    viewbox: Option<ViewBox>,
    draw_hidden: bool,
) -> Result<Vec<Box<dyn Curve>>, roxmltree::Error> {
    let document = roxmltree::Document::parse(svg_string)?;
    Ok(parse_root(
        document.root_element(),
        transform_origin,
        viewbox,
        draw_hidden,
        true,
        None,
    ))
}

/// Parse an SVG file into geometry curves.
pub fn parse_file(
    file_path: &str,
    transform_origin: bool,
    viewbox: Option<ViewBox>,
    draw_hidden: bool,
) -> Result<Vec<Box<dyn Curve>>, Box<dyn std::error::Error>> {
    let svg_string = std::fs::read_to_string(file_path)?;
    Ok(parse_string(&svg_string, transform_origin, viewbox, draw_hidden)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Vector;

    #[test]
    fn parses_simple_svg_path() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
            <path d="M 0 0 L 10 0"/>
        </svg>"#;
        let curves = parse_string(svg, false, None, false).unwrap();
        assert_eq!(curves.len(), 1);
        assert!((curves[0].end() - Vector::new(10.0, 0.0)).magnitude() < 1e-9);
    }

    #[test]
    fn viewbox_transformation_flips_y() {
        let viewbox = ViewBox {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        };
        let transformation = add_viewbox_transformation(None, true, viewbox);
        // A point at y=0 in SVG space becomes y=100 in Cartesian space.
        let point = transformation.apply_affine_transformation(Vector::new(0.0, 0.0));
        assert!((point.x - 0.0).abs() < 1e-9);
        assert!((point.y - 100.0).abs() < 1e-9);
    }

    #[test]
    fn get_view_box_parses_attribute() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 -280 452 280"/>"#;
        let document = roxmltree::Document::parse(svg).unwrap();
        let viewbox = get_view_box(document.root_element()).unwrap();
        assert_eq!(viewbox.x, 0.0);
        assert_eq!(viewbox.y, -280.0);
        assert_eq!(viewbox.width, 452.0);
        assert_eq!(viewbox.height, 280.0);
    }

    #[test]
    fn skips_hidden_elements() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
            <path d="M 0 0 L 10 0" style="display:none"/>
            <path d="M 0 0 L 20 0"/>
        </svg>"#;
        let curves = parse_string(svg, false, None, false).unwrap();
        assert_eq!(curves.len(), 1);
        assert!((curves[0].end() - Vector::new(20.0, 0.0)).magnitude() < 1e-9);
    }

    #[test]
    fn applies_element_transform() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
            <path d="M 0 0 L 10 0" transform="translate(5,0)"/>
        </svg>"#;
        let curves = parse_string(svg, false, None, false).unwrap();
        assert_eq!(curves.len(), 1);
        assert!((curves[0].start() - Vector::new(5.0, 0.0)).magnitude() < 1e-9);
        assert!((curves[0].end() - Vector::new(15.0, 0.0)).magnitude() < 1e-9);
    }
}
