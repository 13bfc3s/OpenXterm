//! Gradients, gloss and raised-surface painting.

/// The amber a broadcast wears wherever it is reported: the toolbar's target
/// count and the banner across the top of a broadcasting split.
///
/// Stated once because the two have to agree. A user glancing at the layout
/// needs "this is live to every pane" to be the same color in both places, or
/// the banner reads as decoration rather than as the same warning.
pub const BROADCAST_WARNING_COLOR: eframe::egui::Color32 =
    eframe::egui::Color32::from_rgb(230, 160, 60);

/// How far a gradient's ends diverge from its base color, as a fraction of the
/// way to white and black. Deliberately small: the goal is surfaces that read
/// as lit rather than as decorated.
pub const GRADIENT_STRENGTH: f32 = 0.055;

/// The top and bottom colors of a surface gradient, derived from one base fill.
///
/// Lighter at the top and darker at the bottom, as if lit from above - the cue
/// that makes a surface read as raised. Derived rather than configured so every
/// theme, including user-defined ones, gets a coherent gradient without needing
/// to specify a second color.
///
/// Light themes get a shallower gradient: the same delta that reads as subtle
/// against a dark panel reads as dirty against a near-white one.
pub fn gradient_stops(
    base: eframe::egui::Color32,
    dark: bool,
    strength: f32,
) -> (eframe::egui::Color32, eframe::egui::Color32) {
    use eframe::egui::Color32;

    let strength = strength.clamp(0.0, 0.5) * if dark { 1.0 } else { 0.6 };
    let shift = |channel: u8, toward: f32| -> u8 {
        let value = channel as f32;
        (value + (toward - value) * strength).clamp(0.0, 255.0) as u8
    };
    let top = Color32::from_rgb(
        shift(base.r(), 255.0),
        shift(base.g(), 255.0),
        shift(base.b(), 255.0),
    );
    let bottom = Color32::from_rgb(
        shift(base.r(), 0.0),
        shift(base.g(), 0.0),
        shift(base.b(), 0.0),
    );
    (top, bottom)
}

/// `color`, see-through: `alpha` of it, from 0 to 1, over what is below.
///
/// Scaled in linear light, which comes out brighter than egui's own helpers
/// (`from_white_alpha`, `linear_multiply`): they did the same up to 0.31, and
/// every see-through color here was picked to look right this way.
pub(super) fn translucent(color: eframe::egui::Color32, alpha: f32) -> eframe::egui::Color32 {
    use eframe::egui::ecolor::{gamma_u8_from_linear_f32, linear_f32_from_gamma_u8};

    let alpha = alpha.clamp(0.0, 1.0);
    let scale = |channel| gamma_u8_from_linear_f32(linear_f32_from_gamma_u8(channel) * alpha);
    eframe::egui::Color32::from_rgba_premultiplied(
        scale(color.r()),
        scale(color.g()),
        scale(color.b()),
        (f32::from(color.a()) * alpha).round() as u8,
    )
}

/// The color of the hairline highlight along a surface's top edge - the "shiny"
/// part. Brighter than the gradient's own top stop so the edge catches light,
/// and translucent so it works over any fill.
pub fn highlight_stroke_color(dark: bool) -> eframe::egui::Color32 {
    if dark {
        translucent(eframe::egui::Color32::WHITE, 0.1)
    } else {
        // A white hairline is invisible on a light surface, so the cue there is
        // a faint dark line along the bottom instead, applied by the caller.
        translucent(eframe::egui::Color32::WHITE, 0.31)
    }
}

/// Paint a vertical gradient into `rect`.
///
/// egui's widget styling takes a single `Color32` per fill and has no gradient
/// support, so this builds the quad itself: four vertices with per-vertex
/// colors, which the tessellator interpolates.
pub fn paint_vertical_gradient(
    painter: &eframe::egui::Painter,
    rect: eframe::egui::Rect,
    top: eframe::egui::Color32,
    bottom: eframe::egui::Color32,
) {
    use eframe::egui::epaint::{Mesh, Vertex};
    use eframe::egui::{pos2, Shape};

    if !rect.is_positive() {
        return;
    }
    let mut mesh = Mesh::default();
    for (position, color) in [
        (rect.left_top(), top),
        (rect.right_top(), top),
        (rect.right_bottom(), bottom),
        (rect.left_bottom(), bottom),
    ] {
        mesh.vertices.push(Vertex {
            pos: pos2(position.x, position.y),
            uv: eframe::egui::epaint::WHITE_UV,
            color,
        });
    }
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    painter.add(Shape::mesh(mesh));
}

/// The frame of a panel whose separator line is over the last point of what the
/// panel holds. egui puts a point beside the contents for its line, so this
/// takes one off the inner margin there: one more would move everything after
/// the panel. `edge` says where the line is; none if the panel shows no line.
pub(super) fn line_within(
    mut frame: eframe::egui::Frame,
    edge: eframe::egui::Margin,
) -> eframe::egui::Frame {
    frame.inner_margin = frame.inner_margin + edge;
    frame
}

/// [`line_within`] for a panel at the top.
pub(super) const LINE_BELOW: eframe::egui::Margin = eframe::egui::Margin {
    bottom: -1,
    ..eframe::egui::Margin::ZERO
};
/// [`line_within`] for a panel at the bottom.
pub(super) const LINE_ABOVE: eframe::egui::Margin = eframe::egui::Margin {
    top: -1,
    ..eframe::egui::Margin::ZERO
};
/// [`line_within`] for a panel on the left.
pub(super) const LINE_RIGHT: eframe::egui::Margin = eframe::egui::Margin {
    right: -1,
    ..eframe::egui::Margin::ZERO
};

/// egui's own inner margin for a panel frame (`Frame::side_top_panel`, used by
/// every `Panel` but the central one).
///
/// A surface gradient has to expand out to it. A panel's `max_rect` is the
/// *content* rect, inset by this much, so shading only that leaves a ring of
/// flat fill around the gradient - and puts the lit hairline a few pixels inside
/// the panel's real top edge, where it reads as a seam across the panel rather
/// than as a lit edge on it.
pub(super) const PANEL_INNER_MARGIN: eframe::egui::Vec2 = eframe::egui::vec2(8.0, 2.0);

/// egui's inner margin for the central panel frame (`Frame::central_panel`),
/// which is square rather than symmetric. Same reasoning as
/// [`PANEL_INNER_MARGIN`].
pub(super) const CENTRAL_PANEL_INNER_MARGIN: f32 = 8.0;

/// How many panes a new split tab starts with. Two is the smallest layout
/// that is actually a split; the (+)/(-) controls take it from there.
pub(super) const DEFAULT_SPLIT_PANES: usize = 2;

/// How far a *button's* gradient diverges from its base fill.
///
/// Stronger than [`GRADIENT_STRENGTH`]: a panel is hundreds of pixels tall, so
/// a shallow ramp still reads as lighting across it, while a button two dozen
/// pixels tall needs more separation between its ends before it reads as raised
/// at all.
pub const BUTTON_GRADIENT_STRENGTH: f32 = 0.11;

/// Interpolate one channel. Deliberately interpolation and not `channel +
/// delta`, for the same reason as [`gradient_stops`]: an offset underflows on
/// pure black and overflows on pure white, silently inverting the ramp.
pub(super) fn lerp_channel(from: u8, to: u8, t: f32) -> u8 {
    let from = from as f32;
    (from + (to as f32 - from) * t).clamp(0.0, 255.0) as u8
}

/// A vertical gradient's color at height `y` within `rect`.
pub(super) fn gradient_color_at(
    rect: eframe::egui::Rect,
    top: eframe::egui::Color32,
    bottom: eframe::egui::Color32,
    y: f32,
) -> eframe::egui::Color32 {
    let height = rect.height();
    let t = if height > 0.0 {
        ((y - rect.top()) / height).clamp(0.0, 1.0)
    } else {
        0.0
    };
    // Premultiplied, which is how `Color32` stores itself and how the
    // tessellator interpolates. Interpolating the alpha too is what lets a stop
    // be translucent - the basis of the gloss wash, which fades to nothing
    // rather than to a color. For opaque stops this is the same result as
    // interpolating rgb alone.
    eframe::egui::Color32::from_rgba_premultiplied(
        lerp_channel(top.r(), bottom.r(), t),
        lerp_channel(top.g(), bottom.g(), t),
        lerp_channel(top.b(), bottom.b(), t),
        lerp_channel(top.a(), bottom.a(), t),
    )
}

/// How finely each corner arc is stepped. Four corners at this many steps is a
/// few dozen triangles per button, and at a typical two-pixel radius the chord
/// error is a small fraction of a pixel.
pub(super) const GRADIENT_ARC_STEPS: usize = 6;

/// A vertical gradient shaped to a rounded rect.
///
/// [`paint_vertical_gradient`] is enough for a panel, whose corners are square.
/// A button's are not, and a square gradient behind a rounded button spills past
/// its outline at the corners - so this walks the rounded outline and fans it
/// from the center, coloring every vertex by its own height.
///
/// The ramp is exact rather than approximated: the color is linear in `y` and
/// each vertex carries its true value there, so the tessellator's barycentric
/// interpolation reproduces it across every triangle no matter how coarsely the
/// arcs are stepped.
///
/// Returned rather than painted so a caller can batch it with other shapes.
pub fn rounded_vertical_gradient(
    rect: eframe::egui::Rect,
    rounding: eframe::egui::CornerRadius,
    top: eframe::egui::Color32,
    bottom: eframe::egui::Color32,
) -> eframe::egui::Shape {
    use eframe::egui::epaint::{Mesh, Vertex, WHITE_UV};
    use eframe::egui::{pos2, Shape};

    if !rect.is_positive() {
        return Shape::Noop;
    }
    // Opposite arcs would cross if a radius exceeded half the shorter side.
    let limit = rect.width().min(rect.height()) / 2.0;
    let clamp = |radius: f32| radius.clamp(0.0, limit);
    let (nw, ne, se, sw) = (
        clamp(rounding.nw.into()),
        clamp(rounding.ne.into()),
        clamp(rounding.se.into()),
        clamp(rounding.sw.into()),
    );
    // Screen space has y growing downward, so an angle of 1.5 quarter-turns
    // points up. Listed so the sweeps join end to start and the angle rises
    // monotonically around the ring, which keeps the winding consistent.
    let quarter = std::f32::consts::FRAC_PI_2;
    let arcs = [
        (pos2(rect.left() + nw, rect.top() + nw), nw, 2.0 * quarter),
        (pos2(rect.right() - ne, rect.top() + ne), ne, 3.0 * quarter),
        (
            pos2(rect.right() - se, rect.bottom() - se),
            se,
            4.0 * quarter,
        ),
        (
            pos2(rect.left() + sw, rect.bottom() - sw),
            sw,
            5.0 * quarter,
        ),
    ];

    let mut mesh = Mesh::default();
    let center = rect.center();
    mesh.vertices.push(Vertex {
        pos: center,
        uv: WHITE_UV,
        color: gradient_color_at(rect, top, bottom, center.y),
    });
    for (arc_center, radius, start) in arcs {
        // A zero radius collapses its sweep onto the corner itself. The
        // resulting degenerate triangles cost nothing and rasterize to nothing,
        // so square corners need no special case.
        for step in 0..=GRADIENT_ARC_STEPS {
            let angle = start + quarter * (step as f32 / GRADIENT_ARC_STEPS as f32);
            let pos = pos2(
                arc_center.x + radius * angle.cos(),
                arc_center.y + radius * angle.sin(),
            );
            mesh.vertices.push(Vertex {
                pos,
                uv: WHITE_UV,
                color: gradient_color_at(rect, top, bottom, pos.y),
            });
        }
    }
    let ring = (mesh.vertices.len() - 1) as u32;
    for index in 0..ring {
        mesh.indices
            .extend_from_slice(&[0, 1 + index, 1 + (index + 1) % ring]);
    }
    Shape::mesh(mesh)
}

/// The shapes that make a widget's rect read as a raised, lit surface: a base
/// fill, a vertical gradient over it, and a hairline highlight along the top
/// edge.
///
/// The base fill is not redundant with the gradient. A mesh is not feathered, so
/// the gradient's curved corners would alias against whatever sits behind them;
/// the base is drawn by the tessellator's anti-aliased rounded-rect path, so
/// those edge pixels blend toward the widget's own color instead of the panel's.
///
/// `pressed` inverts the ramp and drops the highlight, which is what makes a
/// held button read as pushed in rather than merely recolored.
pub fn raised_surface_shapes(
    rect: eframe::egui::Rect,
    rounding: eframe::egui::CornerRadius,
    base: eframe::egui::Color32,
    dark: bool,
    strength: f32,
    pressed: bool,
) -> Vec<eframe::egui::Shape> {
    use eframe::egui::{pos2, Shape, Stroke};

    let (lit, shaded) = gradient_stops(base, dark, strength);
    let (top, bottom) = if pressed {
        (shaded, lit)
    } else {
        (lit, shaded)
    };
    let mut shapes = vec![
        Shape::rect_filled(rect, rounding, base),
        rounded_vertical_gradient(rect, rounding, top, bottom),
    ];
    if !pressed {
        // Inset past the corner arcs so the hairline stays on the straight run
        // of the top edge rather than cutting across the curves.
        let inset = f32::from(rounding.nw.max(rounding.ne));
        let (left, right) = (rect.left() + inset, rect.right() - inset);
        if right > left {
            let y = rect.top() + 0.5;
            shapes.push(Shape::line_segment(
                [pos2(left, y), pos2(right, y)],
                Stroke::new(1.0_f32, highlight_stroke_color(dark)),
            ));
        }
    }
    shapes
}

/// How strong the gloss wash is at each end, as a fraction of full opacity.
///
/// A little higher than [`GRADIENT_STRENGTH`], because a wash tints rather than
/// recolors: it has to survive being composited over an already-colored fill.
pub const GLOSS_STRENGTH: f32 = 0.085;

/// A gloss overlay for a rect that already has a fill: a white wash fading out
/// over the top half, a black wash fading in over the bottom half, and a
/// hairline highlight along the top edge.
///
/// Unlike [`raised_surface_shapes`], this needs no base color, because it does
/// not replace the fill - it composites over it. That is the whole point for
/// tabs and session rows: their fills carry meaning (a session's accent color,
/// the selection highlight, or deliberate translucency so the strip shows
/// through) and recoloring them through [`gradient_stops`] would flatten both
/// the hue and the alpha. A neutral wash lights the surface and leaves the
/// color saying what it said before.
///
/// The two halves meet at the midpoint at zero alpha rather than overlapping
/// across the full height, so the middle of the surface is left exactly as it
/// was instead of picking up a gray veil where the two washes cross.
///
/// Must be painted *above* the fill and *below* the label - see
/// [`NativeWindow::gloss_slot`].
pub fn gloss_shapes(
    rect: eframe::egui::Rect,
    rounding: eframe::egui::CornerRadius,
    dark: bool,
    strength: f32,
) -> Vec<eframe::egui::Shape> {
    use eframe::egui::{pos2, Color32, CornerRadius, Rect, Shape, Stroke};

    if !rect.is_positive() {
        return Vec::new();
    }
    // Light themes get a shallower wash for the same reason light gradients do:
    // the delta that reads as subtle against a dark surface reads as dirty
    // against a near-white one.
    let alpha = strength.clamp(0.0, 0.5) * if dark { 1.0 } else { 0.6 };
    let middle = rect.center().y;
    let upper = Rect::from_x_y_ranges(rect.x_range(), rect.top()..=middle);
    let lower = Rect::from_x_y_ranges(rect.x_range(), middle..=rect.bottom());
    // Each half only rounds the corners it actually owns; the edge where they
    // meet is interior to the shape, so squaring it there is invisible.
    let mut shapes = vec![
        rounded_vertical_gradient(
            upper,
            CornerRadius {
                nw: rounding.nw,
                ne: rounding.ne,
                sw: 0,
                se: 0,
            },
            translucent(Color32::WHITE, alpha),
            Color32::TRANSPARENT,
        ),
        rounded_vertical_gradient(
            lower,
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: rounding.sw,
                se: rounding.se,
            },
            Color32::TRANSPARENT,
            translucent(Color32::BLACK, alpha),
        ),
    ];
    let inset = f32::from(rounding.nw.max(rounding.ne));
    let (left, right) = (rect.left() + inset, rect.right() - inset);
    if right > left {
        let y = rect.top() + 0.5;
        shapes.push(Shape::line_segment(
            [pos2(left, y), pos2(right, y)],
            Stroke::new(1.0_f32, highlight_stroke_color(dark)),
        ));
    }
    shapes
}

/// Reserve a shape slot for a gloss overlay, from *inside* an `egui::Frame`'s
/// content closure.
///
/// `Frame::begin` reserves its own background slot before building the content
/// `Ui` and fills it in on `Frame::end`, so a slot taken as the first thing in
/// the closure lands between the two: above the frame's fill, below everything
/// the closure draws. That is where a gloss belongs, and it is the only way to
/// get there - the frame's rect is not known until the closure has returned, so
/// the overlay cannot simply be painted up front.
///
/// Pair with [`paint_gloss`] once the rect is known. `None` when gradients are
/// switched off, which paints nothing.
pub fn gloss_slot(
    ui: &mut eframe::egui::Ui,
    gradients: bool,
) -> Option<eframe::egui::layers::ShapeIdx> {
    gradients.then(|| ui.painter().add(eframe::egui::Shape::Noop))
}

/// Fill in a slot from [`gloss_slot`], now that `rect` is known.
pub fn paint_gloss(
    ui: &eframe::egui::Ui,
    slot: Option<eframe::egui::layers::ShapeIdx>,
    rect: eframe::egui::Rect,
    rounding: eframe::egui::CornerRadius,
) {
    let Some(slot) = slot else {
        return;
    };
    let shapes = gloss_shapes(rect, rounding, ui.visuals().dark_mode, GLOSS_STRENGTH);
    ui.painter().set(slot, eframe::egui::Shape::Vec(shapes));
}

/// Add `button` with a raised, lit surface in place of egui's flat fill.
///
/// egui draws a button's fill inside `Button::ui` from a single `Color32` and
/// offers no hook to shade it, so the fill is suppressed and painted here
/// instead. The shapes go into a slot reserved *before* the button is added,
/// which puts them under the button's own outline and label without needing a
/// separate layer - so this works inside windows, menus and pop-overs, and not
/// only inside panels the way [`NativeWindow::paint_surface`] does.
///
/// The base color is whatever egui itself would have filled with for the
/// response's current state, so idle, hovered and active stay as distinct as
/// they were: the gradient shades each state's own color rather than replacing
/// all three with one.
///
/// A no-op when gradients are switched off, which leaves egui's flat fill.
pub fn shiny_button(
    ui: &mut eframe::egui::Ui,
    button: eframe::egui::Button<'_>,
    gradients: bool,
) -> eframe::egui::Response {
    use eframe::egui::{Color32, Shape, Vec2};

    if !gradients {
        return ui.add(button);
    }
    let slot = ui.painter().add(Shape::Noop);
    let response = ui.add(button.fill(Color32::TRANSPARENT));
    if !ui.is_rect_visible(response.rect) {
        return response;
    }
    let visuals = *ui.style().interact(&response);
    let shapes = raised_surface_shapes(
        // `Button::ui` expands the frame it paints by the same amount.
        response.rect.expand2(Vec2::splat(visuals.expansion)),
        visuals.corner_radius,
        visuals.weak_bg_fill,
        ui.visuals().dark_mode,
        BUTTON_GRADIENT_STRENGTH,
        response.is_pointer_button_down_on(),
    );
    ui.painter().set(slot, Shape::Vec(shapes));
    response
}

/// Add a button that can be selected, raised only while it is not.
///
/// A selected button keeps egui's flat accent fill: raised and currently-chosen
/// are opposite affordances, so shading the selected one too would blur the one
/// distinction a chooser exists to make.
pub fn shiny_selectable_button(
    ui: &mut eframe::egui::Ui,
    button: eframe::egui::Button<'_>,
    selected: bool,
    gradients: bool,
) -> eframe::egui::Response {
    if selected {
        ui.add(button.selected(true))
    } else {
        shiny_button(ui, button, gradients)
    }
}
