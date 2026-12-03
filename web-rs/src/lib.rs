// qmatom — hydrogen atom orbital viewer, Rust/wasm port of AtomViewer.java.

pub mod charts;
pub mod phasor;
pub mod renderer;
pub mod ui;

use leptos::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{MouseEvent, PointerEvent};

use qmatom_core::model::{self, Model};
use renderer::Renderer;

pub struct Globals {
    pub model: Rc<RefCell<Model>>,
    pub view: RwSignal<usize>,
    pub n: RwSignal<i32>,
    pub l: RwSignal<i32>,
    pub m: RwSignal<i32>,
    pub cubic: RwSignal<bool>,
    pub color: RwSignal<bool>,
    pub stopped: RwSignal<bool>,
    pub axes: RwSignal<bool>,
    pub dims: RwSignal<bool>,
    pub auto_zoom: RwSignal<bool>,
    pub anim_zoom: RwSignal<bool>,
    pub always_norm: RwSignal<bool>,
    pub show_energy: RwSignal<bool>,
    pub show_l: RwSignal<bool>,
    pub show_l2: RwSignal<bool>,
    pub show_radial: RwSignal<bool>,
    pub speed: RwSignal<i32>,
    pub bright: RwSignal<i32>,
    pub scale: RwSignal<i32>,
    pub fps: RwSignal<i32>,
    pub status: RwSignal<String>,
}

thread_local! {
    pub static REQUEST_REBUILD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static PHASOR_BOUND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static GLOBALS: RefCell<Option<Rc<Globals>>> = const { RefCell::new(None) };
    static CLOSURES: RefCell<Option<ClosureStore>> = const { RefCell::new(None) };
}

/// Keeps event/frame closures alive for the lifetime of the app; the fields
/// are never read on purpose.
#[allow(dead_code)]
struct ClosureStore {
    ptr: Vec<Closure<dyn FnMut(PointerEvent)>>,
    dbl: Vec<Closure<dyn FnMut(MouseEvent)>>,
    raf: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>,
}

pub fn globals() -> Rc<Globals> {
    GLOBALS.with(|g| g.borrow().as_ref().unwrap().clone())
}

fn request_raf(f: &Closure<dyn FnMut(f64)>) {
    let win = web_sys::window().unwrap();
    let c: js_sys::Function = f.as_ref().unchecked_ref::<js_sys::Function>().clone();
    win.request_animation_frame(&c).ok();
}

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    let model = Rc::new(RefCell::new(Model::new()));
    let g = Rc::new(Globals {
        model: model.clone(),
        view: RwSignal::new(model::VIEW_REAL),
        n: RwSignal::new(4),
        l: RwSignal::new(3),
        m: RwSignal::new(0),
        cubic: RwSignal::new(false),
        color: RwSignal::new(true),
        stopped: RwSignal::new(false),
        axes: RwSignal::new(true),
        dims: RwSignal::new(false),
        auto_zoom: RwSignal::new(true),
        anim_zoom: RwSignal::new(true),
        always_norm: RwSignal::new(false),
        show_energy: RwSignal::new(true),
        show_l: RwSignal::new(false),
        show_l2: RwSignal::new(false),
        show_radial: RwSignal::new(false),
        speed: RwSignal::new(40),
        bright: RwSignal::new(240),
        scale: RwSignal::new(75),
        fps: RwSignal::new(0),
        status: RwSignal::new(String::new()),
    });
    GLOBALS.with(|s| *s.borrow_mut() = Some(g.clone()));

    // the UI must exist before the renderer looks up its canvases
    leptos::mount::mount_to_body(ui::App);
    // initial control state (Java defaults: real, n=4 f); n first so the
    // l/m selects get populated before set_view rebuilds them
    ui::set_n_public(&g, 4);
    ui::set_view_public(&g, model::VIEW_REAL);
    model.borrow_mut().orbital_changed();
    if let Some(samps) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id("samples"))
    {
        if let Some(sel) = samps.dyn_into::<web_sys::HtmlSelectElement>().ok() {
            sel.set_selected_index(1); // Samples = 15 (default)
        }
    }

    let renderer = Rc::new(RefCell::new(Renderer::new(model.clone())));

    let mut ptr_closures: Vec<Closure<dyn FnMut(PointerEvent)>> = Vec::new();
    Renderer::bind_pointer(renderer.clone(), model.clone(), &mut ptr_closures);
    let mut dbl_closures: Vec<Closure<dyn FnMut(MouseEvent)>> = Vec::new();
    phasor::bind_phasor_pointer(model.clone(), &mut ptr_closures, &mut dbl_closures);

    // frame loop
    let raf_holder: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let fps_state = Rc::new(RefCell::new((0u32, 0.0f64, 0.0f64)));
    let g_frame = g.clone();
    let r_frame = renderer.clone();
    let m_frame = model.clone();
    let holder = raf_holder.clone();
    let fps = fps_state.clone();
    *raf_holder.borrow_mut() = Some(Closure::<dyn FnMut(f64)>::new(move |now: f64| {
        {
            let mut m = m_frame.borrow_mut();
            m.update(now);
        }
        {
            let mut r = r_frame.borrow_mut();
            let inc = m_frame.borrow().frame_inc;
            r.step_inertia(inc);
            let wrap = web_sys::window()
                .unwrap()
                .document()
                .unwrap()
                .get_element_by_id("view3d")
                .unwrap()
                .dyn_into::<web_sys::HtmlElement>()
                .unwrap();
            let w = wrap.client_width().max(64);
            let h = wrap.client_height().max(64);
            r.draw_overlay(w, h);
            {
                let mut m = m_frame.borrow_mut();
                m.last_view_w = w as f64;
                m.last_view_h = h as f64;
            }
            let grid = m_frame.borrow().resolution & !1;
            // reborrow: render needs &mut self only
            r.render(w, h, grid);
        }
        {
            let mut m = m_frame.borrow_mut();
            charts::draw_charts(&mut m);
            phasor::draw_phasors(&mut m);
        }
        if REQUEST_REBUILD.with(|r| r.replace(false)) {
            let n = m_frame.borrow().n_choice;
            ui::set_n_public(&g_frame, n);
        }
        // sync reactive mirrors
        {
            let m = m_frame.borrow();
            if g_frame.bright.get_untracked() != m.brightness_bar {
                g_frame.bright.set(m.brightness_bar);
            }
            if g_frame.scale.get_untracked() != m.scale_bar {
                g_frame.scale.set(m.scale_bar);
            }
            let st = format!(
                "n={} l={} m={}\n{} fps  scale={}  bright={}",
                m.n_choice,
                m.l_choice,
                m.m_choice,
                g_frame.fps.get_untracked(),
                m.scale_bar,
                m.brightness_bar
            );
            if g_frame.status.get_untracked() != st {
                g_frame.status.set(st);
            }
        }
        {
            let mut f = fps.borrow_mut();
            f.0 += 1;
            if now - f.1 > 1000.0 {
                let v = (f.0 as f64 * 1000.0 / (now - f.1)).round() as i32;
                g_frame.fps.set(v);
                f.0 = 0;
                f.1 = now;
            }
            f.2 = now;
        }
        if let Some(cb) = holder.borrow().as_ref() {
            request_raf(cb);
        }
    }));

    CLOSURES.with(|c| {
        *c.borrow_mut() = Some(ClosureStore {
            ptr: ptr_closures,
            dbl: dbl_closures,
            raf: raf_holder.clone(),
        });
    });
    {
        let cb = raf_holder
            .borrow()
            .as_ref()
            .map(|c| c.as_ref().unchecked_ref::<js_sys::Function>().clone());
        if let Some(c) = cb {
            web_sys::window().unwrap().request_animation_frame(&c).ok();
        }
    }
}
