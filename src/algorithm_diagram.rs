//! Dependency-free Rubik's Cube case simulator and SVG renderer.
//!
//! The supplied algorithm is inverted from a solved cube to reconstruct the
//! position that should be recognized before executing that algorithm. The
//! first version intentionally supports standard outer turns only.

#[derive(Clone, Copy)]
struct Sticker {
    position: [i8; 3],
    normal: [i8; 3],
    color: &'static str,
}

#[derive(Clone, Copy)]
struct Move {
    axis: [i8; 3],
    clockwise: bool,
    turns: u8,
}

const YELLOW: &str = "#f6d547";
const WHITE: &str = "#f4f4f4";
const GREEN: &str = "#35ad68";
const BLUE: &str = "#4779d5";
const RED: &str = "#df4d4d";
const ORANGE: &str = "#ed9846";
const SUNE: &str = "R U R' U R U2 R'";

fn dot(left: [i8; 3], right: [i8; 3]) -> i8 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

fn cross(left: [i8; 3], right: [i8; 3]) -> [i8; 3] {
    [
        left[1] * right[2] - left[2] * right[1],
        left[2] * right[0] - left[0] * right[2],
        left[0] * right[1] - left[1] * right[0],
    ]
}

fn scale(vector: [i8; 3], factor: i8) -> [i8; 3] {
    [vector[0] * factor, vector[1] * factor, vector[2] * factor]
}

fn add(left: [i8; 3], right: [i8; 3]) -> [i8; 3] {
    [left[0] + right[0], left[1] + right[1], left[2] + right[2]]
}

fn subtract(left: [i8; 3], right: [i8; 3]) -> [i8; 3] {
    [left[0] - right[0], left[1] - right[1], left[2] - right[2]]
}

fn rotate_quarter(vector: [i8; 3], axis: [i8; 3], positive: bool) -> [i8; 3] {
    let axial = scale(axis, dot(axis, vector));
    let perpendicular = cross(axis, vector);
    if positive { add(axial, perpendicular) } else { subtract(axial, perpendicular) }
}

fn parse_move(token: &str) -> Option<Move> {
    let mut chars = token.chars();
    let face = chars.next()?;
    let suffix = chars.as_str();
    let axis = match face {
        'R' => [1, 0, 0],
        'L' => [-1, 0, 0],
        'U' => [0, 1, 0],
        'D' => [0, -1, 0],
        'F' => [0, 0, 1],
        'B' => [0, 0, -1],
        _ => return None,
    };
    let (clockwise, turns) = match suffix {
        "" => (true, 1),
        "'" => (false, 1),
        "2" => (true, 2),
        _ => return None,
    };
    Some(Move { axis, clockwise, turns })
}

fn inverse(movement: Move) -> Move {
    if movement.turns == 2 {
        movement
    } else {
        Move { clockwise: !movement.clockwise, ..movement }
    }
}

fn apply_move(stickers: &mut [Sticker], movement: Move) {
    // Face-clockwise is a negative right-handed turn around the outward normal.
    let positive = !movement.clockwise;
    for sticker in stickers {
        if dot(sticker.position, movement.axis) != 1 {
            continue;
        }
        for _ in 0..movement.turns {
            sticker.position = rotate_quarter(sticker.position, movement.axis, positive);
            sticker.normal = rotate_quarter(sticker.normal, movement.axis, positive);
        }
    }
}

fn solved_stickers() -> Vec<Sticker> {
    let faces = [
        ([0, 1, 0], [1, 0, 0], [0, 0, -1], YELLOW),
        ([0, -1, 0], [1, 0, 0], [0, 0, 1], WHITE),
        ([0, 0, 1], [1, 0, 0], [0, 1, 0], GREEN),
        ([0, 0, -1], [-1, 0, 0], [0, 1, 0], BLUE),
        ([1, 0, 0], [0, 0, -1], [0, 1, 0], RED),
        ([-1, 0, 0], [0, 0, 1], [0, 1, 0], ORANGE),
    ];
    let mut stickers = Vec::with_capacity(54);
    for (normal, right, up, color) in faces {
        for row in 0..3_i8 {
            for column in 0..3_i8 {
                let position = add(
                    add(normal, scale(right, column - 1)),
                    scale(up, 1 - row),
                );
                stickers.push(Sticker { position, normal, color });
            }
        }
    }
    stickers
}

fn face_basis(normal: [i8; 3]) -> Option<([i8; 3], [i8; 3])> {
    match normal {
        [0, 1, 0] => Some(([1, 0, 0], [0, 0, -1])),
        [0, 0, 1] => Some(([1, 0, 0], [0, 1, 0])),
        [1, 0, 0] => Some(([0, 0, -1], [0, 1, 0])),
        _ => None,
    }
}

fn project(point: [f64; 3]) -> (f64, f64) {
    (
        110.0 + (point[0] - point[2]) * 31.0,
        34.0 + (point[0] + point[2]) * 15.5 - point[1] * 31.0,
    )
}

fn render_stickers(stickers: &[Sticker]) -> String {
    let mut polygons = String::with_capacity(7_000);
    for normal in [[0, 0, 1], [1, 0, 0], [0, 1, 0]] {
        let Some((right, up)) = face_basis(normal) else { continue };
        for sticker in stickers.iter().filter(|sticker| sticker.normal == normal) {
            let center = [
                f64::from(sticker.position[0]) + f64::from(normal[0]) * 0.012,
                f64::from(sticker.position[1]) + f64::from(normal[1]) * 0.012,
                f64::from(sticker.position[2]) + f64::from(normal[2]) * 0.012,
            ];
            let vector = |horizontal: f64, vertical: f64| -> [f64; 3] {
                [
                    center[0] + f64::from(right[0]) * horizontal + f64::from(up[0]) * vertical,
                    center[1] + f64::from(right[1]) * horizontal + f64::from(up[1]) * vertical,
                    center[2] + f64::from(right[2]) * horizontal + f64::from(up[2]) * vertical,
                ]
            };
            let corners = [
                vector(-0.44, 0.44),
                vector(0.44, 0.44),
                vector(0.44, -0.44),
                vector(-0.44, -0.44),
            ];
            let points = corners.iter().map(|corner| {
                let (x, y) = project(*corner);
                format!("{x:.1},{y:.1}")
            }).collect::<Vec<_>>().join(" ");
            polygons.push_str(&format!(
                "<polygon points=\"{points}\" fill=\"{}\" stroke=\"#17191d\" stroke-width=\"2.2\" stroke-linejoin=\"round\"/>",
                sticker.color
            ));
        }
    }

    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 220 170\" role=\"img\" aria-label=\"Sune OLL 27の開始状態。黄色を上、緑を正面にした3面図\"><defs><filter id=\"cube-shadow\" x=\"-30%\" y=\"-30%\" width=\"160%\" height=\"170%\"><feDropShadow dx=\"0\" dy=\"5\" stdDeviation=\"4\" flood-color=\"#000000\" flood-opacity=\".45\"/></filter></defs><g filter=\"url(#cube-shadow)\">{polygons}</g><text x=\"12\" y=\"16\" fill=\"#f5f5f5\" font-family=\"sans-serif\" font-size=\"9\" font-weight=\"700\" letter-spacing=\".8\">U / TOP</text><text x=\"12\" y=\"160\" fill=\"#f5f5f5\" font-family=\"sans-serif\" font-size=\"9\" font-weight=\"700\" letter-spacing=\".8\">F / FRONT</text><path d=\"M 12 145 L 12 132 L 18 138 M 12 132 L 6 138\" fill=\"none\" stroke=\"#f5f5f5\" stroke-width=\"1.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/></svg>"
    )
}

/// Reconstructs the pre-solve case by applying the inverse of the supplied algorithm.
pub fn draw_case_svg(algorithm: &str) -> Option<String> {
    let moves = algorithm.split_whitespace().map(parse_move).collect::<Option<Vec<_>>>()?;
    if moves.is_empty() {
        return None;
    }
    let mut stickers = solved_stickers();
    for movement in moves.into_iter().rev() {
        apply_move(&mut stickers, inverse(movement));
    }
    Some(render_stickers(&stickers))
}

/// The built-in Sune OLL 27 reference case used as the starter lesson.
pub fn sune_case_svg() -> String {
    draw_case_svg(SUNE).unwrap_or_else(|| "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 220 170\"></svg>".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_sune_case_from_the_inverse_algorithm() {
        let svg = sune_case_svg();
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("#f6d547"));
        assert!(svg.contains("F / FRONT"));
        assert!(svg.contains("</svg>"));
    }

    #[test]
    fn rejects_moves_outside_the_supported_outer_face_notation() {
        assert!(draw_case_svg("R U R' U R U2 R'").is_some());
        assert!(draw_case_svg("M U R").is_none());
        assert!(draw_case_svg("").is_none());
    }
}
