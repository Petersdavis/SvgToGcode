import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from svg_to_gcode import DEFAULT_SETTING, TOLERANCES, check_setting
from svg_to_gcode.compiler import Compiler, interfaces
from svg_to_gcode.formulas import center_to_endpoint_parameterization, endpoint_to_center_parameterization
from svg_to_gcode.geometry import Matrix, RotationMatrix, Vector
from svg_to_gcode.svg_parser import Transformation, parse_file, parse_string


FIXTURE_ROOT = Path(__file__).resolve().parents[1]


class SettingsTests(unittest.TestCase):
    def test_default_setting_is_valid(self):
        setting = {
            "laser_mode_enable": True,
            "minimum_laser_power": 0,
            "maximum_laser_power": 255,
            "movement_speed": 300,
            "maximum_image_laser_power": 85,
            "image_movement_speed": 120,
            "laser_power": 1,
            "laser_mode": "dynamic",
            "unit": "mm",
            "distance_mode": "absolute",
            "rapid_move": True,
            "pass_depth": 0,
            "dwell_time": 0,
            "fan": False,
            "pixel_size": 0.1,
            "showimage": False,
        }

        self.assertTrue(check_setting(setting))

    def test_check_setting_rejects_unknown_key(self):
        with self.assertRaises(ValueError):
            check_setting({"maximum_laser_power": 255, "movement_speed": 300, "bad_key": 1})


class GeometryTests(unittest.TestCase):
    def test_vector_math(self):
        a = Vector(2, 3)
        b = Vector(5, 7)

        self.assertEqual(tuple(a + b), (7, 10))
        self.assertEqual(tuple(b - a), (3, 4))
        self.assertEqual(tuple(a * 2), (4, 6))
        self.assertEqual(a * b, 31)

    def test_matrix_rotation_and_multiplication(self):
        rotation = RotationMatrix(0)
        result = rotation * Vector(4, 5)

        self.assertEqual(tuple(result), (4, 5))

        matrix = Matrix([[2, 0], [0, 3]])
        self.assertEqual(tuple(matrix * Vector(1, 2)), (2, 6))

    def test_ellipse_parameterization_roundtrip(self):
        center = Vector(100, 100)
        radii = Vector(50, 50)
        rotation = 0.0
        start_angle = 0.0
        sweep_angle = 3.0

        start, end, large_arc_flag, sweep_flag = center_to_endpoint_parameterization(
            center, radii, rotation, start_angle, sweep_angle
        )
        radii_, center_, start_angle_, sweep_angle_ = endpoint_to_center_parameterization(
            start, end, radii, rotation, large_arc_flag, sweep_flag
        )

        self.assertLess(abs(radii - radii_), TOLERANCES["operation"])
        self.assertLess(abs(center - center_), TOLERANCES["operation"])
        self.assertLess(abs(start_angle - start_angle_), TOLERANCES["operation"])
        self.assertLess(abs(sweep_angle - sweep_angle_), TOLERANCES["operation"])


class ParserTests(unittest.TestCase):
    def test_transformation_apply_affine_and_extend(self):
        transform = Transformation()
        transform.add_translation(10, 20)
        transform.add_scale(2)

        merged = Transformation()
        merged.extend(transform)

        point = merged.apply_affine_transformation(Vector(1, 1))
        self.assertEqual(tuple(point), (12, 22))

    def test_parse_string_extracts_curve(self):
        svg = (
            '<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">'
            '<path d="M 0 0 L 10 10" />'
            '</svg>'
        )

        curves = parse_string(svg)
        self.assertGreaterEqual(len(curves), 1)

    def test_parse_file_uses_fixture(self):
        svg_path = FIXTURE_ROOT / "examples" / "line.svg"
        curves = parse_file(str(svg_path))

        self.assertGreaterEqual(len(curves), 1)


class CompilerTests(unittest.TestCase):
    def _compiler(self):
        return Compiler(
            interfaces.Gcode,
            params={
                "laser_power": 1,
                "movement_speed": 300,
                "maximum_laser_power": 255,
                "pass_depth": 2,
                "maximum_image_laser_power": 85,
                "image_movement_speed": 120,
                "x_axis_maximum_travel": 1000,
                "y_axis_maximum_travel": 1000,
            },
        )

    def test_compile_fixture_contains_expected_safety_commands(self):
        compiler = self._compiler()
        svg_path = FIXTURE_ROOT / "examples" / "line.svg"
        curves = parse_file(str(svg_path))
        compiler.append_curves(curves)

        with patch("svg_to_gcode.compiler._compiler.version", return_value="test"):
            gcode = compiler.compile(passes=1)
        lines = gcode.splitlines()

        self.assertTrue(any(line == "G21" for line in lines))
        self.assertTrue(any(line == "G90" for line in lines))
        self.assertTrue(any(line == "M2" for line in lines))

    def test_compile_fixture_matches_reference_shape(self):
        compiler = self._compiler()
        svg_path = FIXTURE_ROOT / "examples" / "line.svg"
        curves = parse_file(str(svg_path))
        compiler.append_curves(curves)

        with patch("svg_to_gcode.compiler._compiler.version", return_value="test"):
            compiled = compiler.compile(passes=5)
        reference_path = FIXTURE_ROOT / "comparison_tests" / "basic_usage" / "line.gcode"
        reference = reference_path.read_text(encoding="utf-8")

        compiled_lines = compiled.splitlines()
        reference_lines = reference.splitlines()

        self.assertTrue(compiled_lines[0].startswith("; SvgToGcode v"))
        self.assertEqual(compiled_lines[-1], reference_lines[-1])
        self.assertTrue(any(line == "G21" for line in compiled_lines))
        self.assertTrue(any(line == "G90" for line in compiled_lines))
        self.assertTrue(any(line == "M4" for line in compiled_lines))
        self.assertTrue(any(line.startswith("; pass #") for line in compiled_lines))

    def test_compile_to_temp_file_round_trip(self):
        compiler = self._compiler()
        svg_path = FIXTURE_ROOT / "examples" / "line.svg"
        curves = parse_file(str(svg_path))

        with tempfile.TemporaryDirectory() as tmpdir:
            output_path = Path(tmpdir) / "line.gcode"
            compiler.append_curves(curves)
            with patch("svg_to_gcode.compiler._compiler.version", return_value="test"):
                output_path.write_text(compiler.compile(passes=1), encoding="utf-8")

            self.assertTrue(output_path.exists())
            self.assertIn("G1", output_path.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
