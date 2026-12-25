//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::effect::Effect;
use crate::gfx::{Gfx, Layer};
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush),
    Solid,
}

pub struct GlassStyle {
    pub backdrop: Backdrop,
    pub shadow: CompositionNineGridBrush,
    pub shadow_reach: f32,
}

impl GlassStyle {
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, strength: f32) -> Result<GlassStyle> {
        let (reach, corner) = ((34.0 * scale).round(), (22.0 * scale).round());
        let inset = reach + corner;
        let n = (inset * 2.0) as u32 + 2;
        let px = shadow_pixels(n, reach, corner, strength);
        let layer = gfx.layer()?;
        layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
        layer.stretch()?;
        let nine = gfx.compositor.CreateNineGridBrush()?;
        nine.SetInsets(inset)?;
        nine.SetSource(layer.brush())?;
        Ok(GlassStyle { backdrop, shadow: nine, shadow_reach: reach })
    }
}

fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            // A wide soft fall-off plus a tight contact shadow.
            let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
            let tight = (1.0 - (d / (reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.30;
            let a = ((soft + tight) * strength).clamp(0.0, 1.0);
            out.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    out
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    props: CompositionPropertySet,
    backdrop: SpriteVisual,
    tint: SpriteVisual,
    shadow: SpriteVisual,
    rim: ShapeVisual,
    /// Clipped to the shape; its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    lifted: Cell<f32>,
    fade_until: Cell<Option<Instant>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
    notch: RefCell<Option<Notch>>,
}

const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];

/// The colours of a piece that hangs from the edge of the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct NotchLook {
    pub ink: Color,
    /// At the very edge, where it has to go on from the frame of the screen.
    pub top: Color,
    /// One or two.
    pub lights: Vec<Color>,
    /// How thick the lights are, and how long one takes for its way around.
    pub width: f32,
    pub round: Duration,
}

/// What makes a piece that hangs from the edge of the screen look like a part of it.
struct Notch {
    /// The size of the curves beside it.
    flare: f32,
    look: NotchLook,
    /// The curves, and the light that runs along the outline.
    visual: ContainerVisual,
    curves: Vec<Layer>,
    lights: ContainerVisual,
    running: bool,
}

impl Notch {
    /// The size of the curves, in a formula: a flat piece has no room for large ones.
    fn reach(&self) -> String {
        format!("Min({:.1}, g.h * 0.6)", self.flare)
    }
}
/// How thick each part of a light is, and how strong.
const GLOW: [(f32, f32); 3] = [(7.0, 0.16), (3.6, 0.3), (1.6, 1.0)];
/// The colour at the top turns into the other one over this many sizes of a curve.
const FADE: f32 = 1.6;

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay"), h!("up"), h!("t0"), h!("t1")]) {
            props.InsertScalar(n, 0.0)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        let pos3 = expr(&HSTRING::from("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
        let size = expr(h!("Vector2(g.w, g.h)"))?;
        let radius = expr(h!("Vector2(Min(g.r, g.h * (g.up > 0 ? 0.4 : 0.5)), Min(g.r, g.h * (g.up > 0 ? 0.4 : 0.5)))"))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay - g.up)"))?)?;
        geo.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h + g.up)"))?)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;
        let shadow = c.CreateSpriteVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (backdrop, tint) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        for v in [&backdrop, &tint] {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)?;
        }
        let content = c.CreateContainerVisual()?;
        body.Children()?.InsertAtTop(&content)?;
        let above = c.CreateContainerVisual()?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay - g.up + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h + g.up - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Min(g.r, g.h / 2) - 0.5, Min(g.r, g.h / 2) - 0.5)"))?)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&shape)?;

        let kids = root.Children()?;
        kids.InsertAtTop(&shadow)?;
        kids.InsertAtTop(&body)?;
        kids.InsertAtTop(&rim)?;
        kids.InsertAtTop(&above)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            props,
            backdrop,
            tint,
            shadow,
            rim,
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            lifted: Cell::new(0.0),
            fade_until: Cell::new(None),
            frost: RefCell::new(None),
            notch: RefCell::new(None),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// Hang from the edge above, as if the screen ended there: the outline goes on for `up` beyond it, so the
    /// corners there are out of sight, and curves of the size `flare` lead from the edge into the sides.
    pub fn hang(&self, up: f32, flare: f32, look: NotchLook, s: &GlassStyle, p: &Palette) -> Result<()> {
        self.props.InsertScalar(h!("up"), up)?;
        let c = &self.gfx.compositor;
        let (visual, lights) = (c.CreateContainerVisual()?, c.CreateContainerVisual()?);
        lights.SetOpacity(0.0)?;
        self.root.Children()?.InsertAbove(&visual, &self.rim)?;
        self.rim.SetIsVisible(false)?;
        self.notch.replace(Some(Notch { flare, look, visual, curves: vec![], lights, running: false }));
        self.style(s, p)
    }
    /// Other colours; they show with the next `style`, and the light has to be sent off again.
    pub fn repaint(&self, look: NotchLook) {
        if let Some(n) = self.notch.borrow_mut().as_mut().filter(|n| n.look != look) {
            (n.look, n.running) = (look, false);
        }
    }
    /// Let the light run along the outline of what hangs, or go out.
    pub fn run(&self, on: bool) -> Result<()> {
        let mut n = self.notch.borrow_mut();
        let Some(n) = n.as_mut().filter(|n| n.running != on) else { return Ok(()) };
        n.running = on;
        fade(&n.lights, None, if on { 1.0 } else { 0.0 }, Duration::from_millis(300), Duration::ZERO)?;
        let c = &self.gfx.compositor;
        let even = c.CreateLinearEasingFunction()?;
        // Two lights, half the way apart.
        for (name, start) in [(h!("t0"), 0.0), (h!("t1"), 0.5)] {
            if !on {
                put(&self.props, name, 0.0)?;
                continue;
            }
            let a = c.CreateScalarKeyFrameAnimation()?;
            a.InsertKeyFrame(0.0, start)?;
            if start > 0.0 {
                a.InsertKeyFrameWithEasingFunction(1.0 - start, 1.0, &even)?;
                a.InsertKeyFrame(1.0 - start + 0.0001, 0.0)?;
            }
            a.InsertKeyFrameWithEasingFunction(1.0, if start > 0.0 { start } else { 1.0 }, &even)?;
            a.SetDuration(span(n.look.round))?;
            a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
            self.props.StartAnimation(name, &a)?;
        }
        Ok(())
    }
    /// Paint the curves and prepare the lights, in the colours of the palette.
    fn shape_notch(&self, n: &mut Notch) -> Result<()> {
        let c = &self.gfx.compositor;
        let kids = n.visual.Children()?;
        kids.RemoveAll()?;
        n.lights.Children()?.RemoveAll()?;
        n.curves.clear();
        let (left, top) = ("(g.px - g.w * g.ax)", "(g.py - g.h * g.ay)");
        let f = n.reach();
        let px = n.flare.ceil() as u32 * 2;
        for right in [false, true] {
            let l = self.gfx.layer()?;
            let dots = curve_pixels(px, right, n.look.top, n.look.ink);
            l.paint(px as f32, px as f32, 1.0, |p| p.raw(px, px, &dots))?;
            l.stretch()?;
            // One pixel lies under the side, so that no gap shows between them.
            let x = if right { format!("{left} + g.w - 1") } else { format!("{left} - {f}") };
            l.visual.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(format!("Vector3({x}, {top}, 0)")))?)?;
            l.visual.StartAnimation(h!("Size"), &self.expr(&HSTRING::from(format!("Vector2({f} + 1, {f})")))?)?;
            kids.InsertAtTop(&l.visual)?;
            n.curves.push(l);
        }
        kids.InsertAtTop(&n.lights)?;

        // The way of a light: in along the edge, down one side, along the bottom, up the other side and out.
        let k = n.flare / 20.0;
        let reach = 78.0 * k;
        // It sets out and ends this far along the edge of the screen.
        let away = reach * 1.7;
        let way = |i: usize| format!("(g.t{i} * (g.w + 2 * g.h + {:.1}) - {away:.1})", away * 2.0);
        let brush = |i: usize, col: Color, ox: &str, oy: &str| -> Result<CompositionRadialGradientBrush> {
            let d = way(i);
            let x = format!("{left} + Min({d}, 0) + Clamp({d} - g.h, 0, g.w) + Max({d} - 2 * g.h - g.w, 0) - ({ox})");
            let y = format!("{top} + Clamp(Min({d}, 2 * g.h + g.w - {d}), 0, g.h) - ({oy})");
            let b = c.CreateRadialGradientBrush()?;
            b.SetMappingMode(CompositionMappingMode::Absolute)?;
            b.SetEllipseRadius(Vector2 { X: reach, Y: reach })?;
            for (at, a) in [(0.0, 1.0), (0.3, 0.75), (0.7, 0.2), (1.0, 0.0)] {
                b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col.alpha(col.a * a)))?)?;
            }
            b.StartAnimation(h!("EllipseCenter"), &self.expr(&HSTRING::from(format!("Vector2({x}, {y})")))?)?;
            Ok(b)
        };
        let lit = |v: &ShapeVisual, geo: &CompositionGeometry, ox: &str, oy: &str| -> Result<()> {
            for (i, col) in n.look.lights.iter().enumerate() {
                for (wide, a) in GLOW {
                    let s = c.CreateSpriteShapeWithGeometry(geo)?;
                    s.SetStrokeThickness(wide * k * n.look.width)?;
                    s.SetStrokeBrush(&brush(i, col.alpha(a), ox, oy)?)?;
                    v.Shapes()?.Append(&s)?;
                }
            }
            n.lights.Children()?.InsertAtTop(v)
        };
        // Sides and bottom, from where the curves end.
        let v = c.CreateShapeVisual()?;
        v.SetSize(self.rim.Size()?)?;
        let cut = c.CreateInsetClip()?;
        cut.StartAnimation(h!("TopInset"), &self.expr(&HSTRING::from(format!("{top} + {f}")))?)?;
        v.SetClip(&cut)?;
        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(format!("Vector2({left}, {top} - g.up)")))?)?;
        geo.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h + g.up)"))?)?;
        geo.StartAnimation(h!("CornerRadius"), &self.expr(h!("Vector2(Min(g.r, g.h * (g.up > 0 ? 0.4 : 0.5)), Min(g.r, g.h * (g.up > 0 ? 0.4 : 0.5)))"))?)?;
        lit(&v, &geo.cast()?, "0", "0")?;
        // Of each circle beside it only the quarter that touches it can be seen.
        let over = 4.0 * k;
        for right in [false, true] {
            let v = c.CreateShapeVisual()?;
            let x = if right { format!("{left} + g.w - {over:.1}") } else { format!("{left} - {f}") };
            v.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(format!("Vector3({x}, {top}, 0)")))?)?;
            v.StartAnimation(h!("Size"), &self.expr(&HSTRING::from(format!("Vector2({f} + {over:.1}, {f})")))?)?;
            let geo = c.CreateEllipseGeometry()?;
            geo.StartAnimation(h!("Radius"), &self.expr(&HSTRING::from(format!("Vector2({f}, {f})")))?)?;
            let cx = if right { format!("{f} + {over:.1}") } else { "0".into() };
            geo.StartAnimation(h!("Center"), &self.expr(&HSTRING::from(format!("Vector2({cx}, {f})")))?)?;
            lit(&v, &geo.cast()?, &x, top)?;
        }
        // Along the edge of the screen it comes out of nowhere and goes back there.
        let long = reach + away;
        for right in [false, true] {
            for (i, col) in n.look.lights.iter().enumerate() {
                let v = c.CreateShapeVisual()?;
                let x = if right { format!("{left} + g.w + {f}") } else { format!("{left} - {f} - {long:.1}") };
                v.SetSize(Vector2 { X: long, Y: 8.0 * k })?;
                v.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(format!("Vector3({x}, {top}, 0)")))?)?;
                let past = if right { format!("({} - 2 * g.h - g.w)", way(i)) } else { format!("(0 - {})", way(i)) };
                v.StartAnimation(h!("Opacity"), &self.expr(&HSTRING::from(format!("1 - Clamp({past} / {away:.1}, 0, 1)")))?)?;
                let geo = c.CreateLineGeometry()?;
                geo.SetEnd(Vector2 { X: long, Y: 0.0 })?;
                for (wide, a) in GLOW {
                    let s = c.CreateSpriteShapeWithGeometry(&geo)?;
                    s.SetStrokeThickness(wide * k * n.look.width)?;
                    s.SetStrokeBrush(&brush(i, col.alpha(a), &x, top)?)?;
                    v.Shapes()?.Append(&s)?;
                }
                n.lights.Children()?.InsertAtTop(&v)?;
            }
        }
        Ok(())
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        match &s.backdrop {
            Backdrop::Live => {
                // Raw blur washes colours out; put some life back.
                let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                let fx = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, if p.dark { 1.55 } else { 1.35 });
                let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                brush.SetSourceParameter(h!("behind"), &c.CreateHostBackdropBrush()?)?;
                self.backdrop.SetBrush(&brush)?;
            }
            Backdrop::Wallpaper(b) => self.backdrop.SetBrush(b)?,
            Backdrop::Solid => self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?,
        }
        if let Some(f) = &*self.frost.borrow() {
            let live = matches!(s.backdrop, Backdrop::Live);
            if live {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, s.shadow_reach * 0.6))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            f.SetIsVisible(live)?;
        }
        // The wallpaper is drawn as if the sprite were the whole screen.
        let expr = |e: &HSTRING| self.expr(e);
        if let Backdrop::Wallpaper(_) = s.backdrop {
            self.backdrop.StopAnimation(h!("Offset"))?;
            self.backdrop.StopAnimation(h!("Size"))?;
            self.backdrop.SetOffset(Vector3::default())?;
            self.backdrop.SetSize(self.rim.Size()?)?;
        } else {
            self.backdrop.StartAnimation(h!("Offset"), &expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            self.backdrop.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
        }
        if let Some(n) = self.notch.borrow_mut().as_mut() {
            self.shape_notch(n)?;
        }
        let tint = c.CreateLinearGradientBrush()?;
        tint.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        tint.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.tint.0))?)?;
        tint.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.tint.1))?)?;
        self.tint.SetBrush(&tint)?;
        if let Some(n) = &*self.notch.borrow() {
            let b = c.CreateLinearGradientBrush()?;
            b.SetMappingMode(CompositionMappingMode::Absolute)?;
            b.SetStartPoint(Vector2::default())?;
            b.StartAnimation(h!("EndPoint"), &self.expr(&HSTRING::from(format!("Vector2(0, {} * {FADE})", n.reach())))?)?;
            for (at, col) in [(0.0, n.look.top), (1.0, n.look.ink)] {
                b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col))?)?;
            }
            self.tint.SetBrush(&b)?;
            // A part of the screen casts no shadow on it.
            self.shadow.SetIsVisible(false)?;
        }

        let rim = c.CreateLinearGradientBrush()?;
        rim.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        rim.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(0.0, ui_color(p.rim))?)?;
        rim.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(1.0, ui_color(p.rim.alpha(p.rim.a * 0.3)))?)?;
        self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?.SetStrokeBrush(&rim)?;

        self.shadow.SetBrush(&s.shadow)?;
        let r = s.shadow_reach;
        self.shadow.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {r}, g.py - g.h * g.ay - g.up - {r} + {}, 0)", (r * 0.18).round())))?)?;
        self.shadow.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + g.up + {})", r * 2.0, r * 2.0)))?)
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        self.rim.SetSize(s)?;
        self.content.Parent()?.cast::<Visual>()?.SetSize(s)
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - {h} * g.ay, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        let now = Instant::now();
        let target = self.numbers(s);
        let mut vals = self.values.borrow_mut();
        for (i, a) in vals.iter_mut().enumerate() {
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], spring, now)?;
        }
        Ok(())
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: r.cy(), Z: 0.0 })?;
        scale(&self.root, None, if down { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    /// Rise towards the pointer by `dy` pixels; 0 to lie down again.
    pub fn lift(&self, dy: f32, on: Option<Spring>) -> Result<()> {
        if self.lifted.replace(dy) == dy {
            return Ok(());
        }
        go(&self.root, h!("Offset.Y"), None, dy, on, Duration::ZERO)
    }
    /// The point that stays while the glass grows, for expressions about it.
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Fade and scale in from the point nearest its owner.
    pub fn pop_in(&self, from: (f32, f32), time: Duration) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        zoom(&self.root, Some(0.93), 1.0, time)
    }
    pub fn pop_out(&self, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade(&self.root, None, 0.0, time, Duration::ZERO)?;
        zoom(&self.root, None, 0.96, time)
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Finish a `pop_out`. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None),
            other => Ok(other),
        }
    }
}

/// A square of `n` pixels without the quarter of a circle, whose middle is the lower outer corner.
fn curve_pixels(n: u32, right: bool, top: Color, ink: Color) -> Vec<u8> {
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        let ink = top.mix(ink, (y as f32 + 0.5) / (n as f32 * FADE));
        for x in 0..n {
            let x = if right { n - 1 - x } else { x };
            let d = (x as f32 + 0.5).hypot(n as f32 - y as f32 - 0.5);
            // Twice the size it is shown at, so the soft edge is two pixels wide.
            let a = ((d - n as f32) / 2.0 + 0.5).clamp(0.0, 1.0);
            out.extend([ink.b, ink.g, ink.r, 1.0].map(|v| (v * a * 255.0).round() as u8));
        }
    }
    out
}

/// Run one number on a spring in the compositor, starting from where it is and how fast it moves.
pub fn drive(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    let from = a.value(now);
    let v = a.go(now, target, spring);
    match spring {
        Some(s) if !a.settled(now) => {
            let x = c.CreateSpringScalarAnimation()?;
            x.SetDampingRatio(s.zeta)?;
            x.SetPeriod(span(s.period()))?;
            x.SetInitialValue(&single(from)?)?;
            x.SetInitialVelocity(v)?;
            x.SetFinalValue(&single(target)?)?;
            props.StartAnimation(name, &x)
        }
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn curves_lead_from_the_edge_into_the_side() {
        let at = |v: &[u8], x: usize, y: usize| v[(y * 24 + x) * 4 + 3];
        let (l, r) = (curve_pixels(24, false, Color::WHITE, Color::WHITE), curve_pixels(24, true, Color::WHITE, Color::WHITE));
        assert_eq!((at(&l, 23, 0), at(&l, 0, 23), at(&l, 0, 12)), (255, 0, 0));
        assert_eq!((at(&r, 0, 0), at(&r, 23, 23), at(&r, 23, 12)), (255, 0, 0));
    }
}
