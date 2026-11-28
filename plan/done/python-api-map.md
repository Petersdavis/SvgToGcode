# Python package API map for migration

This document captures the current Python public API that the Rust port must preserve.

## Top-level package boundary

```mermaid
flowchart LR
    API[svg_to_gcode package] --> G[geometry]
    API --> P[svg_parser]
    API --> C[compiler]
    API --> F[formulas]

    G --> G1[Vector(x, y)]
    G --> G2[Matrix(matrix_list)]
    G --> G3[IdentityMatrix(size)]
    G --> G4[RotationMatrix(angle, inverse=False)]
    G --> G5[Curve + Line + Arc + Bézier + Chain types]

    P --> P1[Transformation()]
    P --> P2[Path(d, transformation)]
    P --> P3[parse_root(root, transform_origin=True, viewbox=None, draw_hidden=False, visible_root=True, root_transformation=None)]
    P --> P4[parse_string(svg_string, transform_origin=True, viewbox=None, draw_hidden=False)]
    P --> P5[parse_file(file_path, transform_origin=True, viewbox=None, draw_hidden=False)]

    C --> C1[Interface]
    C --> C2[Gcode]
    C --> C3[FanControlledGcode]
    C --> C4[Compiler(interface_class, custom_header=None, custom_footer=None, params=None)]

    F --> F1[tolerance_constrain(value, maximum, minimum, tolerance=TOLERANCES['operation'])]
    F --> F2[linear_map(min, max, t)]
    F --> F3[inv_linear_map(min, max, t_p)]
    F --> F4[angle_between_vectors(v1, v2)]
    F --> F5[center_to_endpoint_parameterization(center, radii, rotation, start_angle, sweep_angle)]
    F --> F6[endpoint_to_center_parameterization(start, end, radii, rotation_rad, large_arc_flag, sweep_flag)]
```

## Internal semantic units

### `geometry`

- [`Vector`](../../svg_to_gcode/geometry/_vector.py:1): 2D coordinate and vector arithmetic
- [`Matrix`](../../svg_to_gcode/geometry/_matrix.py:6): linear algebra helper for affine transforms
- [`IdentityMatrix`](../../svg_to_gcode/geometry/_matrix.py:68): identity matrix helper
- [`RotationMatrix`](../../svg_to_gcode/geometry/_matrix.py:74): 2D rotation matrix helper
- [`Curve`](../../svg_to_gcode/geometry/_abstract_curve.py:5): base curve abstraction
- [`Line`](../../svg_to_gcode/geometry/_line.py:7), [`CircularArc`](../../svg_to_gcode/geometry/_circular_arc.py:9), [`EllipticalArc`](../../svg_to_gcode/geometry/_elliptical_arc.py:8), [`QuadraticBezier`](../../svg_to_gcode/geometry/_quadratic_bazier.py:5), [`CubicBazier`](../../svg_to_gcode/geometry/_cubic_bazier.py:5): path primitives
- [`Chain`](../../svg_to_gcode/geometry/_abstract_chain.py:7), [`LineSegmentChain`](../../svg_to_gcode/geometry/_line_segment_chain.py:6), [`SmoothArcChain`](../../svg_to_gcode/geometry/_smooth_arc_chain.py:10): ordered curve collections
- [`RasterImage`](../../svg_to_gcode/geometry/_raster_image.py:6): image-backed drawable element

### `svg_parser`

- [`Transformation`](../../svg_to_gcode/svg_parser/_transformation.py:7): affine transform accumulator and applicator
- [`Path`](../../svg_to_gcode/svg_parser/_path.py:13): SVG path parser and curve factory
- [`_has_style`](../../svg_to_gcode/svg_parser/_parser_methods.py:15): style predicate helper
- [`add_viewbox_transformation`](../../svg_to_gcode/svg_parser/_parser_methods.py:22): viewBox and origin normalization
- [`get_viewBox`](../../svg_to_gcode/svg_parser/_parser_methods.py:71): extract document viewBox metadata
- [`parse_root`](../../svg_to_gcode/svg_parser/_parser_methods.py:99): recursive DOM traversal and curve extraction
- [`parse_string`](../../svg_to_gcode/svg_parser/_parser_methods.py:174): string wrapper for root parsing
- [`parse_file`](../../svg_to_gcode/svg_parser/_parser_methods.py:191): file wrapper for root parsing

### `compiler`

- [`Interface`](../../svg_to_gcode/compiler/interfaces/_abstract_interface.py:1): backend command contract
- [`Gcode`](../../svg_to_gcode/compiler/interfaces/_gcode.py:12): GRBL-compatible implementation
- [`FanControlledGcode`](../../svg_to_gcode/compiler/interfaces/_fan_controlled_gcode.py:5): fan-aware extension
- [`Compiler`](../../svg_to_gcode/compiler/_compiler.py:20): curve/image compilation pipeline
- Compiler substeps: line-chain emission, image raster emission, safety header/footer, modal state tracking, passes handling, bounding-box safety checks

### `formulas`

- ellipse endpoint/center conversions
- vector angle computations
- tolerance clamping and utility mapping helpers

## Porting target

The Rust implementation should preserve this surface first, then re-home the internal units into a smaller number of crates/modules while keeping the same high-level behavior.

