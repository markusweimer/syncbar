/// One-shot tool: generates status icon PNGs into assets/icons/.
/// Run once and commit the output; never needed at app runtime.
use std::f32::consts::PI;

const SIZE: u32 = 44;
const SCALE: f32 = SIZE as f32;

// Status variants (name, RGBA color)
const VARIANTS: &[(&str, [u8; 4])] = &[
    ("idle",         [76,  175,  80, 255]),  // green
    ("syncing",      [33,  150, 243, 255]),  // blue
    ("error",        [244,  67,  54, 255]),  // red
    ("paused",       [158, 158, 158, 255]),  // gray
    ("disconnected", [100, 100, 100, 255]),  // dark gray
];

fn main() {
    std::fs::create_dir_all("assets/icons").expect("create assets/icons");
    for (name, color) in VARIANTS {
        let rgba = render(color);
        write_png(&format!("assets/icons/{name}.png"), &rgba, SIZE, SIZE);
        println!("wrote assets/icons/{name}.png");
    }
}

fn render(color: &[u8; 4]) -> Vec<u8> {
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let cx = SCALE / 2.0;
    let cy = SCALE / 2.0;
    let outer = SCALE / 2.0 - 1.5;  // outer radius of the arc band
    let inner = outer - SCALE * 0.18; // arc stroke width ≈ 18% of canvas

    // Draw using soft coverage (supersampling 4×4 per pixel)
    for py in 0..SIZE {
        for px in 0..SIZE {
            let mut coverage = 0.0f32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let x = px as f32 + (sx as f32 + 0.5) / 4.0;
                    let y = py as f32 + (sy as f32 + 0.5) / 4.0;
                    if sample(x, y, cx, cy, outer, inner) {
                        coverage += 1.0 / 16.0;
                    }
                }
            }
            if coverage > 0.0 {
                let idx = ((py * SIZE + px) * 4) as usize;
                rgba[idx]     = color[0];
                rgba[idx + 1] = color[1];
                rgba[idx + 2] = color[2];
                rgba[idx + 3] = (color[3] as f32 * coverage) as u8;
            }
        }
    }
    rgba
}

fn sample(x: f32, y: f32, cx: f32, cy: f32, outer: f32, inner: f32) -> bool {
    let dx = x - cx;
    let dy = y - cy;
    let r = (dx * dx + dy * dy).sqrt();
    if r < inner || r > outer {
        return false;
    }

    // Angle in [0, 2π), 0 = right, increasing counter-clockwise (screen-y flipped)
    let mut angle = dy.atan2(dx);  // [-π, π]
    if angle < 0.0 { angle += 2.0 * PI; }

    // Top arc: covers roughly 200°–340° (upper half, gap at right for arrowhead)
    // Bottom arc: covers 20°–160°
    let top_arc    = arc_contains(angle, deg(200.0), deg(340.0));
    let bottom_arc = arc_contains(angle, deg(20.0),  deg(160.0));

    // Arrowheads: filled triangles at arc endpoints
    let top_arrow    = arrowhead(x, y, cx, cy, outer, inner, deg(340.0), 1.0);
    let bottom_arrow = arrowhead(x, y, cx, cy, outer, inner, deg(160.0), -1.0);

    top_arc || bottom_arc || top_arrow || bottom_arrow
}

fn arc_contains(angle: f32, start: f32, end: f32) -> bool {
    if start < end {
        angle >= start && angle <= end
    } else {
        angle >= start || angle <= end
    }
}

fn deg(d: f32) -> f32 {
    d * PI / 180.0
}

/// Triangle arrowhead at the tip of an arc.
/// `tip_angle` is where the arc ends; `dir` is +1 for CCW tip or -1 for CW.
fn arrowhead(x: f32, y: f32, cx: f32, cy: f32, outer: f32, inner: f32,
             tip_angle: f32, dir: f32) -> bool {
    let mid_r = (outer + inner) / 2.0;
    // Tip point
    let tip_x = cx + tip_angle.cos() * mid_r;
    let tip_y = cy + tip_angle.sin() * mid_r;

    // The two base corners, perpendicular to the arc at that angle
    let perp = tip_angle + dir * PI / 2.0;
    let half_base = (outer - inner) * 1.1;
    let b1x = tip_x + perp.cos() * half_base + (-dir * tip_angle.sin()) * (outer - inner) * 1.4;
    let b1y = tip_y + perp.sin() * half_base + ( dir * tip_angle.cos()) * (outer - inner) * 1.4;
    let b2x = tip_x - perp.cos() * half_base + (-dir * tip_angle.sin()) * (outer - inner) * 1.4;
    let b2y = tip_y - perp.sin() * half_base + ( dir * tip_angle.cos()) * (outer - inner) * 1.4;

    point_in_triangle(x, y, tip_x, tip_y, b1x, b1y, b2x, b2y)
}

fn sign(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    (px - bx) * (ay - by) - (ax - bx) * (py - by)
}

fn point_in_triangle(
    px: f32, py: f32,
    ax: f32, ay: f32,
    bx: f32, by: f32,
    cx: f32, cy: f32,
) -> bool {
    let d1 = sign(px, py, ax, ay, bx, by);
    let d2 = sign(px, py, bx, by, cx, cy);
    let d3 = sign(px, py, cx, cy, ax, ay);
    let has_neg = (d1 < 0.0) || (d2 < 0.0) || (d3 < 0.0);
    let has_pos = (d1 > 0.0) || (d2 > 0.0) || (d3 > 0.0);
    !(has_neg && has_pos)
}

fn write_png(path: &str, rgba: &[u8], width: u32, height: u32) {
    use png::{BitDepth, ColorType, Encoder};
    let file = std::fs::File::create(path).expect("create file");
    let mut enc = Encoder::new(file, width, height);
    enc.set_color(ColorType::Rgba);
    enc.set_depth(BitDepth::Eight);
    let mut writer = enc.write_header().expect("png header");
    writer.write_image_data(rgba).expect("png data");
}
