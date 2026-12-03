// Phasor panel: amplitude circles for the combination/basis views.
// Ported from createPhasors / drawPhasors / editMag / editMagClick.

use qmatom_core::model::{Model, PhasorState};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, MouseEvent, PointerEvent};

fn canvas() -> Option<HtmlCanvasElement> {
    web_sys::window()?
        .document()?
        .get_element_by_id("phasors")?
        .dyn_into::<HtmlCanvasElement>()
        .ok()
}

fn ctx(cv: &HtmlCanvasElement) -> Option<CanvasRenderingContext2d> {
    cv.get_context("2d")
        .ok()?
        .and_then(|o| o.dyn_into::<CanvasRenderingContext2d>().ok())
}

pub fn is_visible(model: &Model) -> bool {
    model.view_index > 1 && !model.phasor_rows.is_empty()
}

pub fn draw_phasors(model: &mut Model) {
    if !is_visible(model) {
        return;
    }
    let Some(cv) = canvas() else { return };
    // height for the row count (5-row views need more room)
    let needed = (model.phasor_rows.len() as f64 * 48.0 + 12.0) as u32;
    if needed > cv.height() {
        cv.set_height(needed.min(560));
        let _ = cv.set_attribute("style", &format!("height: {}px", cv.height()));
    }
    let n_rows = model.phasor_rows.len();
    let h = cv.height() as f64;
    let sz = (cv.width() as f64 / 7.0).floor().clamp(14.0, 40.0);
    let row_h = ((h - 16.0) / n_rows as f64).max(sz + 6.0);
    for p in model.phasors.iter_mut() {
        let row = ((p.y / 40.0).round() as usize).min(n_rows.saturating_sub(1));
        let col = (p.x / 40.0).round();
        p.x = 10.0 + col * (sz + 4.0);
        p.y = 4.0 + row as f64 * row_h;
        p.w = sz;
        p.h = sz;
    }
    let Some(g) = ctx(&cv) else { return };
    g.clear_rect(0.0, 0.0, cv.width() as f64, cv.height() as f64);
    g.set_fill_style_str("#8ad");
    g.set_font("10px ui-monospace, monospace");
    for (y, label) in model.phasor_rows.iter() {
        // rows store the authored (pre-layout) y; recompute display position
        let row = ((*y / 40.0).round() as usize).min(n_rows.saturating_sub(1));
        let dy = 4.0 + row as f64 * row_h + 13.0;
        g.fill_text(label, 8.0, dy).ok();
    }
    let selected = model.selected_phasor;
    for (i, p) in model.phasors.iter().enumerate() {
        let (re, im, mag) = match p.state {
            PhasorState::Basis(idx) => {
                let st = &model.states[idx];
                (st.re, st.im, st.mag())
            }
            PhasorState::Derived { basis, idx } => {
                let ds = &model.bases[basis].alt_states[idx];
                (ds.re, ds.im, ds.mag())
            }
        };
        let ss = p.w;
        let ss2 = ss / 2.0;
        let x = p.x + ss2;
        let y = p.y + ss2;
        let yel = selected == Some(i);
        g.set_stroke_style_str(if yel {
            "#ff0"
        } else if mag == 0.0 {
            "#777"
        } else {
            "#fff"
        });
        g.stroke_rect(p.x, p.y, ss, ss);
        let xa = re * ss2;
        let ya = -im * ss2;
        g.begin_path();
        g.move_to(x, y);
        g.line_to(x + xa, y + ya);
        g.stroke();
        g.begin_path();
        g.move_to(x + xa - 1.0, y + ya);
        g.line_to(x + xa + 1.0, y + ya);
        g.move_to(x + xa, y + ya - 1.0);
        g.line_to(x + xa, y + ya + 1.0);
        g.stroke();
    }
}

fn ev_pos(e: &PointerEvent) -> Option<(f64, f64)> {
    let t = e.target()?;
    let cv = t.dyn_into::<HtmlCanvasElement>().ok()?;
    if cv.id() != "phasors" {
        return None;
    }
    let rect = cv.get_bounding_client_rect();
    Some((
        e.client_x() as f64 - rect.x(),
        e.client_y() as f64 - rect.y(),
    ))
}

fn mouse_pos(e: &MouseEvent) -> Option<(f64, f64)> {
    let t = e.target()?;
    let cv = t.dyn_into::<HtmlCanvasElement>().ok()?;
    if cv.id() != "phasors" {
        return None;
    }
    let rect = cv.get_bounding_client_rect();
    Some((
        e.client_x() as f64 - rect.x(),
        e.client_y() as f64 - rect.y(),
    ))
}

pub fn bind_phasor_pointer(
    model: Rc<RefCell<Model>>,
    closures: &mut Vec<Closure<dyn FnMut(PointerEvent)>>,
    dbl_closures: &mut Vec<Closure<dyn FnMut(MouseEvent)>>,
) {
    // Delegate from the document: the panel canvas is created/removed by the
    // view switcher, so binding to it directly would go stale.
    let target: web_sys::EventTarget = web_sys::window().unwrap().document().unwrap().into();
    let drag = Rc::new(RefCell::new((false, 0.0f64, 0.0f64)));

    let find = |m: &Model, x: f64, y: f64| -> Option<usize> {
        m.phasors.iter().position(|p| p.inside(x, y))
    };

    let (m_d, d_d) = (model.clone(), drag.clone());
    let down = Closure::<dyn FnMut(PointerEvent)>::new(move |e: PointerEvent| {
        let Some((x, y)) = ev_pos(&e) else { return };
        let mut m = m_d.borrow_mut();
        let pi = find(&m, x, y);
        m.selected_phasor = pi;
        if let Some(pi) = pi {
            m.selected_state = Some(match m.phasors[pi].state {
                PhasorState::Basis(idx) => qmatom_core::model::Sel::Basis(idx),
                PhasorState::Derived { basis, idx } => qmatom_core::model::Sel::Derived { basis, idx },
            });
            *d_d.borrow_mut() = (true, x, y);
            m.changing_derived_states = false;
        }
    });
    target
        .add_event_listener_with_callback("pointerdown", down.as_ref().unchecked_ref())
        .ok();
    closures.push(down);

    let (m_m, d_m) = (model.clone(), drag.clone());
    let mv = Closure::<dyn FnMut(PointerEvent)>::new(move |e: PointerEvent| {
        let (dragging, _, _) = *d_m.borrow();
        if !dragging {
            return;
        }
        let Some((x, y)) = ev_pos(&e) else { return };
        m_m.borrow_mut().edit_mag(x, y);
    });
    target
        .add_event_listener_with_callback("pointermove", mv.as_ref().unchecked_ref())
        .ok();
    closures.push(mv);

    let (m_u, d_u) = (model.clone(), drag.clone());
    let up = Closure::<dyn FnMut(PointerEvent)>::new(move |e: PointerEvent| {
        let (dragging, dx, dy) = *d_u.borrow();
        if !dragging {
            return;
        }
        *d_u.borrow_mut() = (false, 0.0, 0.0);
        let Some((x, y)) = ev_pos(&e) else { return };
        let mut m = m_u.borrow_mut();
        if ((x - dx).powi(2) + (y - dy).powi(2)).sqrt() < 4.0 {
            m.edit_mag_click();
        }
        m.changing_derived_states = false;
    });
    target
        .add_event_listener_with_callback("pointerup", up.as_ref().unchecked_ref())
        .ok();
    closures.push(up);

    let m_db = model.clone();
    let dbl = Closure::<dyn FnMut(MouseEvent)>::new(move |e: MouseEvent| {
        let Some((x, y)) = mouse_pos(&e) else { return };
        let mut m = m_db.borrow_mut();
        let pi = find(&m, x, y);
        m.selected_phasor = pi;
        if pi.is_some() {
            m.enter_selected_state();
        }
    });
    target
        .add_event_listener_with_callback("dblclick", dbl.as_ref().unchecked_ref())
        .ok();
    dbl_closures.push(dbl);
}
