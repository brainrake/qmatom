// Control panel in Leptos: menus, sliders, checkboxes; canvases for the 3D
// view, charts and phasors. Dynamic option lists are rebuilt on the DOM
// exactly like the verified TypeScript port (Java parity).

use qmatom_core::coeff::{CODE_LETTER, L1_REAL_TEXT, L2_REAL_TEXT, L3_CUBIC_REAL_TEXT, L3_REAL_TEXT};
use qmatom_core::model::{
    MODE_ANGLE, MODE_ROTATE_X, MODE_ROTATE_Y, MODE_ROTATE_Z, MODE_SLICE, SLICE_NONE,
    VIEW_COMPLEX, VIEW_NAMES, VIEW_REAL,
};
use crate::Globals;
use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{HtmlOptionElement, HtmlSelectElement};

fn doc() -> web_sys::Document {
    web_sys::window().unwrap().document().unwrap()
}

fn select(id: &str) -> Option<HtmlSelectElement> {
    doc()
        .get_element_by_id(id)?
        .dyn_into::<HtmlSelectElement>()
        .ok()
}

fn add_option(sel: &HtmlSelectElement, text: &str, value: &str) {
    let o = doc()
        .create_element("option")
        .unwrap()
        .dyn_into::<HtmlOptionElement>()
        .unwrap();
    o.set_text(text);
    o.set_value(value);
    let _ = sel.append_child(&o);
}

pub fn set_n_public(g: &Globals, n: i32) {
    set_n(g, n);
}

pub fn set_n(g: &Globals, n: i32) {
    let l = {
        let m = g.model.borrow();
        m.l_choice
    };
    {
        let mut m = g.model.borrow_mut();
        m.n_choice = n;
    }
    g.n.set(n);
    if let Some(nsel) = select("n") {
        if nsel.length() > 0 && nsel.selected_index() != n - 1 {
            nsel.set_selected_index(n - 1);
        }
    }
    let Some(lsel) = select("l") else { return };
    lsel.set_inner_html("");
    for i in 0..n {
        let label = if i < 6 {
            format!("l = {} ({})", i, CODE_LETTER[i as usize])
        } else {
            format!("l = {}", i)
        };
        add_option(&lsel, &label, &i.to_string());
    }
    if l < n {
        lsel.set_selected_index(l);
    }
    set_l(g);
    g.model.borrow_mut().orbital_changed();
}

pub fn set_l(g: &Globals) {
    let Some(lsel) = select("l") else { return };
    // empty selects (before the first set_n) keep the model's choice
    let l = if lsel.length() > 0 {
        lsel.selected_index()
    } else {
        g.model.borrow().l_choice
    };
    let view = g.model.borrow().view_index;
    let n = g.model.borrow().n_choice;
    {
        let mut m = g.model.borrow_mut();
        m.l_choice = l;
    }
    let Some(msel) = select("m") else { return };
    msel.set_inner_html("");
    if view == VIEW_REAL {
        let cube = g.model.borrow().cubic;
        if l == 0 {
            add_option(&msel, &format!("{}s", n), "0");
        } else if l == 1 {
            for (i, t) in L1_REAL_TEXT.iter().enumerate() {
                add_option(&msel, &format!("{}{}", n, t), &i.to_string());
            }
        } else if l == 2 {
            for (i, t) in L2_REAL_TEXT.iter().enumerate() {
                add_option(&msel, &format!("{}{}", n, t), &i.to_string());
            }
        } else if l == 3 && !cube {
            for (i, t) in L3_REAL_TEXT.iter().enumerate() {
                add_option(&msel, &format!("{}{}", n, t), &i.to_string());
            }
        } else if l == 3 && cube {
            for (i, t) in L3_CUBIC_REAL_TEXT.iter().enumerate() {
                add_option(&msel, &format!("{}{}", n, t), &i.to_string());
            }
        } else {
            let mut idx = 0;
            add_option(&msel, "m = 0", "0");
            idx += 1;
            for i in 1..=l {
                add_option(&msel, &format!("m = +-{} (+)", i), &idx.to_string());
                idx += 1;
                add_option(&msel, &format!("m = +-{} (-)", i), &idx.to_string());
                idx += 1;
            }
        }
    } else {
        for i in -l..=l {
            add_option(&msel, &format!("m = {}", i), &(i + l).to_string());
        }
        msel.set_selected_index(l);
    }
    if msel.selected_index() < 0 {
        msel.set_selected_index(0);
    }
    save_m_choice(g);
}

/// mChooser index -> quantum m: complex views list m = -l .. l
pub fn save_m_choice(g: &Globals) {
    let Some(msel) = select("m") else { return };
    if msel.length() == 0 {
        return;
    }
    let idx = msel.selected_index();
    let mut m = g.model.borrow_mut();
    m.m_choice = if m.view_index == VIEW_REAL {
        idx
    } else {
        idx - m.l_choice
    };
}

pub fn set_view_public(g: &Globals, v: usize) {
    set_view(g, v);
}

fn set_view(g: &Globals, v: usize) {
    g.view.set(v);
    {
        let mut m = g.model.borrow_mut();
        m.view_index = v;
        m.rebuild_phasors();
        m.selected_state = None;
    }
    let single = v <= VIEW_COMPLEX;
    if single {
        g.model.borrow_mut().mouse_mode = MODE_ANGLE;
    }
    if single {
        // the n/l/m selects are re-created by the view switcher; rebuild them
        // once Leptos has flushed the DOM (frame loop picks this up)
        crate::REQUEST_REBUILD.with(|r| r.set(true));
    } else {
        set_l(g);
        let any_active = g.model.borrow().states.iter().any(|s| s.mag() > 0.0);
        if !any_active {
            let mut m = g.model.borrow_mut();
            if let Some(p) = m.phasors.first() {
                let state = p.state;
                match state {
                    qmatom_core::model::PhasorState::Basis(idx) => m.states[idx].set(1.0, 0.0),
                    qmatom_core::model::PhasorState::Derived { basis, idx } => {
                        m.convert_basis_to_derived(basis);
                        m.bases[basis].alt_states[idx].set(1.0, 0.0);
                        m.convert_derived_to_basis(basis, true);
                    }
                }
            }
        }
    }
}

#[component]
pub fn App() -> impl IntoView {

    let view_sel = move |ev: web_sys::Event| {
        let g = crate::globals();
        let v = event_target_value(&ev).parse::<usize>().unwrap_or(0);
        set_view(&g, v);
    };
    let n_sel = move |ev: web_sys::Event| {
        let g = crate::globals();
        let idx = event_target_value(&ev).parse::<i32>().unwrap_or(3);
        set_n(&g, idx + 1);
    };
    let l_sel = move |_ev: web_sys::Event| {
        let g = crate::globals();
        set_l(&g);
        g.model.borrow_mut().orbital_changed();
    };
    let m_sel = move |_ev: web_sys::Event| {
        let g = crate::globals();
        save_m_choice(&g);
        g.model.borrow_mut().orbital_changed();
    };

    let n_opts = || {
        (1..=16i32)
            .map(|i| {
                view! { <option value=(i - 1).to_string()>{format!("n = {}", i)}</option> }
            })
            .collect_view()
    };

    view! {
      <div id="app">
        <div class="topbar" id="topbar">
          <div class="tb-group">
            <span class="g-label">"Orbital"</span>
            <select id="view" on:change=view_sel>
                {VIEW_NAMES
                    .iter()
                    .enumerate()
                    .map(|(i, name)| {
                        view! { <option value=i.to_string()>{*name}</option> }
                    })
                    .collect_view()}
            </select>
            <Show when=move || (crate::globals().view.get() <= 1) fallback=|| ()>
                <select id="n" on:change=n_sel>{n_opts()}</select>
                <select id="l" on:change=l_sel></select>
                <select id="m" on:change=m_sel></select>
            </Show>
          </div>
          <div class="tb-group">
            <span class="g-label">"View"</span>
            <select id="slice" on:change=move |ev: web_sys::Event| {
                let g = crate::globals();
                let v = event_target_value(&ev).parse::<usize>().unwrap_or(0);
                let mut m = g.model.borrow_mut();
                m.slice_sel = v;
                if v != SLICE_NONE {
                    m.mouse_mode = MODE_SLICE;
                }
            }>
                <option value="0">"No Slicing"</option>
                <option value="1">"Show X Slice"</option>
                <option value="2">"Show Y Slice"</option>
                <option value="3">"Show Z Slice"</option>
            </select>
            <Show when=move || (crate::globals().view.get() > 1) fallback=|| ()>
            <select id="mode" on:change=move |ev: web_sys::Event| {
                let g = crate::globals();
                let v = event_target_value(&ev).parse::<usize>().unwrap_or(0);
                g.model.borrow_mut().mouse_mode = match v {
                    1 => MODE_ROTATE_X,
                    2 => MODE_ROTATE_Y,
                    3 => MODE_ROTATE_Z,
                    4 => MODE_SLICE,
                    _ => MODE_ANGLE,
                };
            }>
                <option value="0">"Mouse = Adjust View"</option>
                <option value="1">"Mouse = Rotate X"</option>
                <option value="2">"Mouse = Rotate Y"</option>
                <option value="3">"Mouse = Rotate Z"</option>
                <option value="4">"Mouse = Slice"</option>
            </select>
            </Show>
          </div>
          <div class="tb-group">
            <span class="g-label">"Render"</span>
            <select id="samples" on:change=move |ev: web_sys::Event| {
                let g = crate::globals();
                let v = event_target_value(&ev).parse::<usize>().unwrap_or(1);
                g.model.borrow_mut().samples = [9usize, 15, 25, 35, 45, 55][v.min(5)];
            }>
                <option value="0">"Samples = 9 (fastest)"</option>
                <option value="1">"Samples = 15 (default)"</option>
                <option value="2">"Samples = 25"</option>
                <option value="3">"Samples = 35"</option>
                <option value="4">"Samples = 45"</option>
                <option value="5">"Samples = 55 (best)"</option>
            </select>

            <label>
                <input type="checkbox" id="chk-color" checked=true on:change=move |ev| {
                let g = crate::globals();
                    let v = event_target_checked(&ev);
                    g.color.set(v);
                    g.model.borrow_mut().color = v;
                }/>
                "Phase as Color"
            </label>
            <label>
                <input type="checkbox" id="chk-stopped" on:change=move |ev| {
                let g = crate::globals();
                    let v = event_target_checked(&ev);
                    g.stopped.set(v);
                    g.model.borrow_mut().stopped = v;
                }/>
                "Stopped"
            </label>
            <label>
                <input type="checkbox" id="chk-cubic" on:change=move |ev| {
                let g = crate::globals();
                    let v = event_target_checked(&ev);
                    g.cubic.set(v);
                    g.model.borrow_mut().cubic = v;
                    set_l(&g);
                    g.model.borrow_mut().orbital_changed();
                }/>
                "Cubic f"
            </label>
            <label>
                <input type="checkbox" id="chk-axes" checked=true on:change=move |ev| {
                let g = crate::globals();
                    let v = event_target_checked(&ev);
                    g.axes.set(v);
                    g.model.borrow_mut().axes_view = v;
                }/>
                "Axes"
            </label>
            <label>
                <input type="checkbox" id="chk-dims" on:change=move |ev| {
                let g = crate::globals();
                    let v = event_target_checked(&ev);
                    g.dims.set(v);
                    g.model.borrow_mut().dimensions = v;
                }/>
                "Dimensions"
            </label>
            <label>
                <input type="checkbox" id="chk-autozoom" checked=true on:change=move |ev| {
                let g = crate::globals();
                    let v = event_target_checked(&ev);
                    g.auto_zoom.set(v);
                    g.model.borrow_mut().auto_zoom = v;
                }/>
                "Auto Scale"
            </label>
            <label>
                <input type="checkbox" id="chk-animzoom" checked=true on:change=move |ev| {
                let g = crate::globals();
                    let v = event_target_checked(&ev);
                    g.anim_zoom.set(v);
                    g.model.borrow_mut().animated_zoom = v;
                }/>
                "Animated Scaling"
            </label>
            <label>
                <input type="checkbox" id="chk-alwaysnorm" on:change=move |ev| {
                let g = crate::globals();
                    let v = event_target_checked(&ev);
                    g.always_norm.set(v);
                    g.model.borrow_mut().always_norm = v;
                }/>
                "Always Normalize"
            </label>
          </div>
          <div class="tb-group">
            <span class="g-label">"Charts"</span>
            <label>
                <input type="checkbox" id="chk-energy" checked=true on:change=move |ev| {
                let g = crate::globals();
                    let v = event_target_checked(&ev);
                    g.show_energy.set(v);
                    g.model.borrow_mut().show_energy = v;
                }/>
                "Energy"
            </label>
            <label>
                <input type="checkbox" id="chk-l" on:change=move |ev| {
                let g = crate::globals();
                    let v = event_target_checked(&ev);
                    g.show_l.set(v);
                    g.model.borrow_mut().show_l = v;
                }/>
                "Angular Mom."
            </label>
            <label>
                <input type="checkbox" id="chk-l2" on:change=move |ev| {
                let g = crate::globals();
                    let v = event_target_checked(&ev);
                    g.show_l2.set(v);
                    g.model.borrow_mut().show_l2 = v;
                }/>
                "Ang. Mom.^2"
            </label>
            <label>
                <input type="checkbox" id="chk-radial" on:change=move |ev| {
                let g = crate::globals();
                    let v = event_target_checked(&ev);
                    g.show_radial.set(v);
                    g.model.borrow_mut().show_radial = v;
                }/>
                "Radial"
            </label>
          </div>
          <div class="tb-group">
            <button on:click=move |_| {
                let g = crate::globals();
                let mut m = g.model.borrow_mut();
                m.do_clear();
                m.selected_state = None;
                m.rebuild_phasors();
            }>"Clear"</button>
            <button on:click=move |_| {
                let g = crate::globals();
                g.model.borrow_mut().normalize();
            }>"Normalize"</button>
            <button on:click=move |_| {
                let g = crate::globals();
                g.model.borrow_mut().maximize();
            }>"Maximize"</button>
          </div>
        </div>

        <div class="viewwrap" id="viewwrap">
            <div class="view3d" id="view3d">
                <canvas id="gl3d"></canvas>
                <canvas id="ov3d"></canvas>
                <div id="status">{move || crate::globals().status.get()}</div>
            </div>
            <Show when=move || (crate::globals().view.get() > 1) fallback=|| ()>
                <div class="phasorwrap" id="phasorwrap">
                    <h2>"State Amplitudes"</h2>
                    <canvas id="phasors" width="200" height="200"></canvas>
                </div>
            </Show>
        </div>

        <div class="charts" id="charts">
            <Show when=move || crate::globals().show_energy.get() fallback=|| ()>
                <canvas id="chart-energy" width="640" height="64"></canvas>
            </Show>
            <Show when=move || crate::globals().show_l.get() fallback=|| ()>
                <canvas id="chart-l" width="640" height="88"></canvas>
            </Show>
            <Show when=move || crate::globals().show_l2.get() fallback=|| ()>
                <canvas id="chart-l2" width="640" height="88"></canvas>
            </Show>
            <Show when=move || crate::globals().show_radial.get() fallback=|| ()>
                <canvas id="chart-radial" width="640" height="88"></canvas>
            </Show>
        </div>

        <div class="bottom" id="bottom">
            <div class="slider">
                <label>"Speed"</label>
                <input id="speed" type="range" min="1" max="180" value="40"
                    on:input=move |ev| {
                let g = crate::globals();
                        let v: f64 = event_target_value(&ev).parse().unwrap_or(40.0);
                        g.speed.set(v as i32);
                        g.model.borrow_mut().speed = v;
                    }/>
            </div>
            <div class="slider">
                <label>"Brightness"</label>
                <input id="brightness" type="range" min="1" max="4000" value="240"
                    prop:value=move || crate::globals().bright.get().to_string()
                    on:input=move |ev| {
                let g = crate::globals();
                        let v: f64 = event_target_value(&ev).parse().unwrap_or(240.0);
                        g.bright.set(v as i32);
                        let mut m = g.model.borrow_mut();
                        if m.best_brightness != 0.0 {
                            m.user_bright_mult = (v / 100.0).exp() / m.best_brightness;
                        }
                    }/>
            </div>
            <div class="slider">
                <label>"Resolution"</label>
                <input id="resolution" type="range" min="20" max="300" value="100"
                    on:input=move |ev| {
                let g = crate::globals();
                        let v: i32 = event_target_value(&ev).parse().unwrap_or(100.0) as i32;
                        g.model.borrow_mut().resolution = v & !1;
                    }/>
            </div>
            <div class="slider">
                <label>"Scale"</label>
                <input id="scale" type="range" min="5" max="1620" value="75"
                    prop:value=move || crate::globals().scale.get().to_string()
                    on:input=move |ev| {
                let g = crate::globals();
                        let v: i32 = event_target_value(&ev).parse().unwrap_or(75.0) as i32;
                        g.scale.set(v);
                        let mut m = g.model.borrow_mut();
                        m.scale_bar = v;
                        m.manual_scale = true;
                        m.scale_dirty = true;
                    }/>
            </div>
        </div>
      </div>
    }
}
