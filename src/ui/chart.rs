use super::theme::Colors;
use crate::{
    models::*,
    utils::{formatting::bytes, time::stamp},
};
use eframe::egui::*;
pub fn draw(ui: &mut Ui, c: Colors, q: &Query, r: &Report, unit: usize) -> Option<i64> {
    let (area, response) = ui.allocate_exact_size(vec2(ui.available_width(), 222.), Sense::click());
    let p = ui.painter_at(area);
    let plot = Rect::from_min_max(
        area.min + vec2(if unit == 1 { 132. } else { 100. }, 12.),
        area.max - vec2(28., 30.),
    );
    let max = r
        .buckets
        .values()
        .map(|b| b.total)
        .max()
        .unwrap_or(0)
        .max(4);
    let count = (q.end - q.start + q.width - 1) / q.width;
    let step = plot.width() / count as f32;
    let y = |v: u64| plot.bottom() - plot.height() * (v as f64 / max as f64) as f32;
    let font = FontId::proportional(12.);
    for i in 0..=4 {
        let n = max / 4 * i;
        let h = y(n);
        p.hline(plot.x_range(), h, Stroke::new(1.0_f32, c.line));
        p.text(
            pos2(plot.left() - 10., h),
            Align2::RIGHT_CENTER,
            bytes(n, unit),
            font.clone(),
            c.muted,
        );
    }
    let mut last = None;
    let mut clicked = None;
    let labels = if plot.width() > 580. { 6 } else { 4 };
    for i in 0..count {
        let t = q.start + i * q.width;
        let x = plot.left() + (i as f32 + 0.5) * step;
        if i % (count / labels).max(1) == 0 && i < count - 1 {
            p.text(
                pos2(x, plot.bottom() + 16.),
                Align2::CENTER_CENTER,
                stamp(
                    t,
                    if q.width < 60 {
                        "%H:%M:%S"
                    } else if q.end - q.start > 86400 {
                        "%b %d %Hh"
                    } else {
                        "%H:%M"
                    },
                ),
                font.clone(),
                c.muted,
            );
        }
        let hover = response
            .hover_pos()
            .is_some_and(|pos| plot.contains(pos) && (pos.x - x).abs() < step / 2.);
        let bucket = r.buckets.get(&t);
        if hover || q.selected == Some(t) {
            p.vline(x, plot.y_range(), Stroke::new(1.5_f32, c.accent));
        }
        if hover {
            let info = if let Some(b) = bucket {
                let (name, n) = b.leader();
                format!(
                    "Total   {}\n{name}   {}\n{} / {} complete seconds · {} lost",
                    bytes(b.total, unit),
                    bytes(n, unit),
                    b.good,
                    (q.end - t).min(q.width),
                    b.lost
                )
            } else {
                "No samples".into()
            };
            response.clone().on_hover_text_at_pointer(format!(
                "{}  ·  {} s\n{info}",
                stamp(t, "%F %T"),
                q.width
            ));
            if response.clicked() && bucket.is_some() {
                clicked = Some(t)
            }
        }
        let Some(b) = bucket else {
            last = None;
            continue;
        };
        let a = pos2(x, y(b.total));
        let top = pos2(x, y(b.leader().1));
        if let Some((prev, leader)) = last {
            let mut mesh = Mesh::default();
            for point in [prev, a] {
                mesh.colored_vertex(point, c.blue.gamma_multiply(0.21));
                mesh.colored_vertex(pos2(point.x, plot.bottom()), c.blue.gamma_multiply(0.01));
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(1, 2, 3);
            p.add(mesh);
            p.line_segment([prev, a], Stroke::new(2.3_f32, c.blue));
            p.extend(Shape::dashed_line(
                &[leader, top],
                Stroke::new(1.8_f32, c.pink),
                5.,
                4.,
            ));
        }
        if last.is_none()
            || !r.buckets.contains_key(&(t + q.width))
            || hover
            || q.selected == Some(t)
        {
            p.circle_filled(a, 3.5, c.blue);
            p.circle_filled(top, 2.8, c.pink);
        }
        last = Some((a, top));
    }
    if r.buckets.is_empty() {
        let rect = Rect::from_center_size(plot.center(), vec2(280., 44.));
        p.rect_filled(rect, 9, c.card);
        p.text(
            plot.center(),
            Align2::CENTER_CENTER,
            "No samples in this period",
            FontId::proportional(16.),
            c.muted,
        );
    }
    clicked
}
