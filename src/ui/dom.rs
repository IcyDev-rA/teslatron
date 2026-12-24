use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, KeyboardEvent};

pub fn draw_canvas_fit(target: &HtmlCanvasElement, src: &HtmlCanvasElement) {
    let Ok(Some(ctx_obj)) = target.get_context("2d") else {
        return;
    };
    let Ok(ctx) = ctx_obj.dyn_into::<CanvasRenderingContext2d>() else {
        return;
    };
    let tw = target.width() as f64;
    let th = target.height() as f64;
    if tw <= 0.0 || th <= 0.0 || src.width() == 0 || src.height() == 0 {
        return;
    }
    ctx.set_image_smoothing_enabled(false);
    ctx.clear_rect(0.0, 0.0, tw, th);
    let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(src, 0.0, 0.0, tw, th);
}

pub fn draw_canvas_centered(target: &HtmlCanvasElement, src: &HtmlCanvasElement) {
    let Ok(Some(ctx_obj)) = target.get_context("2d") else {
        return;
    };
    let Ok(ctx) = ctx_obj.dyn_into::<CanvasRenderingContext2d>() else {
        return;
    };
    let tw = target.width() as f64;
    let th = target.height() as f64;
    let sw = src.width() as f64;
    let sh = src.height() as f64;
    if tw <= 0.0 || th <= 0.0 || sw <= 0.0 || sh <= 0.0 {
        return;
    }
    ctx.set_image_smoothing_enabled(false);
    let raw_scale = (tw / sw).min(th / sh);
    let scale = if raw_scale >= 1.0 {
        raw_scale.floor()
    } else {
        raw_scale
    };
    let dw = (sw * scale).round();
    let dh = (sh * scale).round();
    ctx.clear_rect(0.0, 0.0, tw, th);
    let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
        src,
        ((tw - dw) * 0.5).floor(),
        ((th - dh) * 0.5).floor(),
        dw,
        dh,
    );
}

pub fn is_typing_target(ev: &KeyboardEvent) -> bool {
    let Some(el) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
        return false;
    };
    let tag = el.tag_name().to_uppercase();
    tag == "INPUT" || tag == "TEXTAREA" || tag == "SELECT"
}

pub fn now_time_string() -> String {
    let d = js_sys::Date::new_0();
    let h24 = d.get_hours();
    let m = d.get_minutes();
    let ampm = if h24 >= 12 { "PM" } else { "AM" };
    let h12 = match h24 % 12 {
        0 => 12,
        n => n,
    };
    format!("{h12}:{m:02} {ampm}")
}

pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
