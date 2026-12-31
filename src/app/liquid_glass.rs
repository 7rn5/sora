use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use leptos::prelude::*;
use wasm_bindgen::{closure::Closure, JsCast, JsValue};
use web_sys::{
    CanvasRenderingContext2d, CssStyleDeclaration, Element, HtmlCanvasElement, HtmlImageElement, WebGl2RenderingContext,
    WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlTexture, WebGlUniformLocation, Window,
};

const VERTEX_SHADER: &str = r#"#version 300 es
layout(location = 0) in vec2 a_position;
out vec2 v_uv;

void main() {
    v_uv = a_position * 0.5 + 0.5;
    gl_Position = vec4(a_position, 0.0, 1.0);
}"#;

const BLUR_SHADER: &str = r#"#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 out_color;
uniform sampler2D u_source;
uniform vec2 u_direction;

void main() {
    vec4 color = texture(u_source, v_uv) * 0.2270270270;
    color += texture(u_source, v_uv + u_direction * 1.3846153846) * 0.3162162162;
    color += texture(u_source, v_uv - u_direction * 1.3846153846) * 0.3162162162;
    color += texture(u_source, v_uv + u_direction * 3.2307692308) * 0.0702702703;
    color += texture(u_source, v_uv - u_direction * 3.2307692308) * 0.0702702703;
    out_color = color;
}"#;

const GLASS_SHADER: &str = r#"#version 300 es
precision highp float;
in vec2 v_uv;
out vec4 out_color;

uniform sampler2D u_backdrop;
uniform sampler2D u_blurred;
uniform vec2 u_resolution;
uniform vec2 u_lens_center;
uniform vec2 u_lens_half_size;
uniform vec3 u_tint;
uniform vec3 u_accent;
uniform float u_drag;
uniform float u_time;

float rounded_box(vec2 point, vec2 half_size, float radius) {
    vec2 q = abs(point) - half_size + radius;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

vec3 gaussian_vertical(vec2 uv) {
    vec2 step_y = vec2(0.0, 1.0 / u_resolution.y);
    vec3 color = texture(u_blurred, uv).rgb * 0.2270270270;
    color += texture(u_blurred, uv + step_y * 1.3846153846).rgb * 0.3162162162;
    color += texture(u_blurred, uv - step_y * 1.3846153846).rgb * 0.3162162162;
    color += texture(u_blurred, uv + step_y * 3.2307692308).rgb * 0.0702702703;
    color += texture(u_blurred, uv - step_y * 3.2307692308).rgb * 0.0702702703;
    return color;
}

void main() {
    vec2 pixel = v_uv * u_resolution;
    float outer_distance = rounded_box(
        pixel - u_resolution * 0.5,
        vec2(u_resolution.x * 0.5 - 1.0, u_resolution.y * 0.5 - 3.0),
        min(u_resolution.y * 0.5, 32.0)
    );
    float outer_mask = 1.0 - smoothstep(-0.8, 1.1, outer_distance);

    if (outer_mask <= 0.001) {
        out_color = vec4(0.0);
        return;
    }

    float lens_distance = rounded_box(
        pixel - u_lens_center,
        u_lens_half_size,
        min(u_lens_half_size.y, u_lens_half_size.x)
    );
    float lens_mask = 1.0 - smoothstep(-1.4, 1.3, lens_distance);

    vec2 local = (pixel - u_lens_center) / max(u_lens_half_size, vec2(1.0));
    float radial = length(local);
    vec2 radial_direction = local / max(radial, 0.001);
    float bend_band = exp(-pow((radial - 0.78) * 4.4, 2.0));
    vec2 bend = radial_direction * bend_band * (0.0024 + u_drag * 0.0018);

    vec2 refracted_uv = clamp(v_uv + bend, vec2(0.002), vec2(0.998));
    vec3 sharp = texture(u_backdrop, refracted_uv).rgb;
    vec3 blurred = gaussian_vertical(refracted_uv);

    float panel_blur = mix(0.36, 0.56, outer_mask);
    vec3 panel_color = mix(sharp, blurred, panel_blur);
    panel_color = mix(panel_color, u_tint, 0.12);
    panel_color += vec3(0.025);

    float chroma = 0.0012 + u_drag * 0.0008;
    vec3 red_sample = texture(u_backdrop, clamp(refracted_uv + radial_direction * chroma, vec2(0.002), vec2(0.998))).rgb;
    vec3 blue_sample = texture(u_backdrop, clamp(refracted_uv - radial_direction * chroma, vec2(0.002), vec2(0.998))).rgb;
    vec3 refracted = vec3(red_sample.r, sharp.g, blue_sample.b);
    vec3 lens_color = mix(refracted, blurred, 0.66);
    lens_color = mix(lens_color, u_tint, 0.16);

    float rim = exp(-pow((radial - 0.90) * 17.0, 2.0));
    float upper_light = exp(-pow((local.y - 0.83) * 11.0, 2.0))
        * (1.0 - smoothstep(0.45, 1.0, abs(local.x)));
    float lower_light = exp(-pow((local.y + 0.88) * 15.0, 2.0))
        * (1.0 - smoothstep(0.4, 1.0, abs(local.x)));

    lens_color += vec3(0.16, 0.19, 0.24) * rim;
    lens_color += vec3(1.0) * upper_light * 0.23;
    lens_color += u_accent * lower_light * 0.07;
    lens_color += vec3(sin(u_time * 0.8 + local.x * 2.0) * 0.006);

    vec3 final_color = mix(panel_color, lens_color, lens_mask);
    float alpha = outer_mask * (0.74 + lens_mask * 0.15);
    out_color = vec4(final_color * alpha, alpha);
}"#;

struct BlurUniforms {
    program: WebGlProgram,
    source: Option<WebGlUniformLocation>,
    direction: Option<WebGlUniformLocation>,
}

struct GlassUniforms {
    program: WebGlProgram,
    backdrop: Option<WebGlUniformLocation>,
    blurred: Option<WebGlUniformLocation>,
    resolution: Option<WebGlUniformLocation>,
    lens_center: Option<WebGlUniformLocation>,
    lens_half_size: Option<WebGlUniformLocation>,
    tint: Option<WebGlUniformLocation>,
    accent: Option<WebGlUniformLocation>,
    drag: Option<WebGlUniformLocation>,
    time: Option<WebGlUniformLocation>,
}

struct GlassFrame {
    canvas: HtmlCanvasElement,
    nav: Element,
    gl: WebGl2RenderingContext,
    blur: BlurUniforms,
    glass: GlassUniforms,
    _buffer: WebGlBuffer,
    backdrop_texture: WebGlTexture,
    blurred_texture: WebGlTexture,
    framebuffer: WebGlFramebuffer,
    image: HtmlImageElement,
    snapshot_canvas: HtmlCanvasElement,
    _image_onload: Closure<dyn FnMut()>,
    backdrop_ready: Rc<Cell<bool>>,
    backdrop_dirty: Rc<Cell<bool>>,
    snapshot_requested: Rc<Cell<bool>>,
    width: u32,
    height: u32,
    dpr: f64,
    current_x: f32,
    velocity_x: f32,
    scale: f32,
    last_frame: f64,
    reduced_motion: bool,
    tint: [f32; 3],
    accent: [f32; 3],
}

impl Drop for GlassFrame {
    fn drop(&mut self) {
        self.image.set_onload(None);
    }
}

struct AnimationLoop {
    callback: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>,
    frame_id: Rc<Cell<i32>>,
    _event_handlers: Vec<Closure<dyn FnMut(web_sys::Event)>>,
}

impl Drop for AnimationLoop {
    fn drop(&mut self) {
        if let Some(window) = web_sys::window() {
            let frame_id = self.frame_id.get();
            if frame_id != 0 {
                let _ = window.cancel_animation_frame(frame_id);
            }
        }
        self.callback.borrow_mut().take();
    }
}

struct LiquidGlassController {
    _animation: AnimationLoop,
}

impl LiquidGlassController {
    fn start(canvas: HtmlCanvasElement, nav: Element) -> Result<Self, JsValue> {
        let window = web_sys::window().ok_or_else(|| JsValue::from_str("window is unavailable"))?;
        let gl = canvas
            .get_context("webgl2")?
            .ok_or_else(|| JsValue::from_str("WebGL2 is unavailable"))?
            .dyn_into::<WebGl2RenderingContext>()?;

        let blur_program = create_program(&gl, VERTEX_SHADER, BLUR_SHADER)?;
        let glass_program = create_program(&gl, VERTEX_SHADER, GLASS_SHADER)?;

        let vertices: [f32; 8] = [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
        let buffer = gl
            .create_buffer()
            .ok_or_else(|| JsValue::from_str("Could not create WebGL buffer"))?;
        gl.bind_buffer(WebGl2RenderingContext::ARRAY_BUFFER, Some(&buffer));
        let vertex_data = js_sys::Float32Array::from(vertices.as_slice());
        gl.buffer_data_with_array_buffer_view(
            WebGl2RenderingContext::ARRAY_BUFFER,
            &vertex_data,
            WebGl2RenderingContext::STATIC_DRAW,
        );
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_with_i32(0, 2, WebGl2RenderingContext::FLOAT, false, 0, 0);

        let backdrop_texture = create_texture(&gl)?;
        let blurred_texture = create_texture(&gl)?;
        let framebuffer = gl
            .create_framebuffer()
            .ok_or_else(|| JsValue::from_str("Could not create WebGL framebuffer"))?;

        let document = window
            .document()
            .ok_or_else(|| JsValue::from_str("Document is unavailable"))?;
        let snapshot_canvas = document
            .create_element("canvas")?
            .dyn_into::<HtmlCanvasElement>()?;
        let snapshot_context = snapshot_canvas
            .get_context("2d")?
            .ok_or_else(|| JsValue::from_str("Canvas 2D is unavailable"))?
            .dyn_into::<CanvasRenderingContext2d>()?;

        let backdrop_ready = Rc::new(Cell::new(false));
        let backdrop_dirty = Rc::new(Cell::new(false));
        let snapshot_requested = Rc::new(Cell::new(true));
        let ready_onload = backdrop_ready.clone();
        let dirty_onload = backdrop_dirty.clone();
        // The image load callback wakes the demand-driven frame loop instead of
        // keeping requestAnimationFrame alive while the snapshot is loading.
        let wake_onload: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
        let wake_onload_ref = wake_onload.clone();
        let gl_onload = gl.clone();
        let texture_onload = backdrop_texture.clone();
        let nav_onload = nav.clone();
        let image = HtmlImageElement::new()?;
        let image_for_load = image.clone();
        let snapshot_canvas_for_load = snapshot_canvas.clone();
        let snapshot_context_for_load = snapshot_context.clone();
        let image_onload = Closure::wrap(Box::new(move || {
            gl_onload.active_texture(WebGl2RenderingContext::TEXTURE0);
            gl_onload.bind_texture(WebGl2RenderingContext::TEXTURE_2D, Some(&texture_onload));
            snapshot_context_for_load.clear_rect(
                0.0,
                0.0,
                snapshot_canvas_for_load.width() as f64,
                snapshot_canvas_for_load.height() as f64,
            );
            let draw = snapshot_context_for_load.draw_image_with_html_image_element(
                &image_for_load,
                0.0,
                0.0,
            );
            if let Err(error) = draw {
                web_sys::console::warn_1(&JsValue::from_str(&format!(
                    "Liquid Glass Canvas 2D snapshot draw failed: {error:?}"
                )));
                return;
            }
            gl_onload.pixel_storei(WebGl2RenderingContext::UNPACK_FLIP_Y_WEBGL, 1);
            let upload = gl_onload.tex_image_2d_with_u32_and_u32_and_html_canvas_element(
                WebGl2RenderingContext::TEXTURE_2D,
                0,
                WebGl2RenderingContext::RGBA8 as i32,
                WebGl2RenderingContext::RGBA,
                WebGl2RenderingContext::UNSIGNED_BYTE,
                &snapshot_canvas_for_load,
            );
            if let Err(error) = upload {
                web_sys::console::warn_1(&JsValue::from_str(&format!(
                    "Liquid Glass WebGL texture upload failed: {error:?}"
                )));
                return;
            }
            ready_onload.set(true);
            dirty_onload.set(true);
            let current_class = nav_onload.get_attribute("class").unwrap_or_default();
            if !current_class.split_whitespace().any(|name| name == "mobile-nav-webgl-active") {
                nav_onload.set_class_name(&format!("{current_class} mobile-nav-webgl-active"));
            }
            if let Some(wake) = wake_onload_ref.borrow().as_ref() {
                wake();
            }
        }) as Box<dyn FnMut()>);
        image.set_onload(Some(image_onload.as_ref().unchecked_ref()));

        configure_texture(&gl, &backdrop_texture);
        configure_texture(&gl, &blurred_texture);

        let blur = BlurUniforms {
            source: gl.get_uniform_location(&blur_program, "u_source"),
            direction: gl.get_uniform_location(&blur_program, "u_direction"),
            program: blur_program,
        };
        let glass = GlassUniforms {
            backdrop: gl.get_uniform_location(&glass_program, "u_backdrop"),
            blurred: gl.get_uniform_location(&glass_program, "u_blurred"),
            resolution: gl.get_uniform_location(&glass_program, "u_resolution"),
            lens_center: gl.get_uniform_location(&glass_program, "u_lens_center"),
            lens_half_size: gl.get_uniform_location(&glass_program, "u_lens_half_size"),
            tint: gl.get_uniform_location(&glass_program, "u_tint"),
            accent: gl.get_uniform_location(&glass_program, "u_accent"),
            drag: gl.get_uniform_location(&glass_program, "u_drag"),
            time: gl.get_uniform_location(&glass_program, "u_time"),
            program: glass_program,
        };

        let computed = window.get_computed_style(&nav)?.ok_or_else(|| JsValue::from_str("Navigation styles are unavailable"))?;
        let left = indicator_left(&computed);
        let bounds = nav.get_bounding_client_rect();
        let initial_x = (bounds.width() * (left as f64 + 10.0) / 100.0 * window.device_pixel_ratio().clamp(1.0, 2.0)) as f32;
        let tint = css_color(&computed, "--surface", [0.08, 0.10, 0.14]);
        let accent = css_color(&computed, "--accent", [0.62, 0.79, 1.0]);
        let reduced_motion = window
            .match_media("(prefers-reduced-motion: reduce)")?
            .map(|query| query.matches())
            .unwrap_or(false);

        let frame = GlassFrame {
            canvas,
            nav: nav.clone(),
            gl,
            blur,
            glass,
            _buffer: buffer,
            backdrop_texture,
            blurred_texture,
            framebuffer,
            image,
            snapshot_canvas,
            _image_onload: image_onload,
            backdrop_ready,
            backdrop_dirty,
            snapshot_requested: snapshot_requested.clone(),
            width: 0,
            height: 0,
            dpr: 1.0,
            current_x: initial_x,
            velocity_x: 0.0,
            scale: 1.0,
            last_frame: 0.0,
            reduced_motion,
            tint,
            accent,
        };

        let state = Rc::new(RefCell::new(frame));
        let callback: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
        let frame_id = Rc::new(Cell::new(0));
        let state_for_callback = state.clone();
        let weak_callback: Weak<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::downgrade(&callback);
        let frame_id_for_callback = frame_id.clone();

        let animation_callback = Closure::wrap(Box::new(move |timestamp: f64| {
            frame_id_for_callback.set(0);
            let keep_running = render_frame(&mut state_for_callback.borrow_mut(), timestamp);

            if keep_running {
                if let Some(callback) = weak_callback.upgrade() {
                    if let Some(window) = web_sys::window() {
                        if let Some(next_frame) = callback.borrow().as_ref() {
                            if let Ok(id) = window.request_animation_frame(next_frame.as_ref().unchecked_ref()) {
                                frame_id_for_callback.set(id);
                            }
                        }
                    }
                }
            }
        }) as Box<dyn FnMut(f64)>);

        *callback.borrow_mut() = Some(animation_callback);

        let weak_callback_for_events = Rc::downgrade(&callback);
        let frame_id_for_events = frame_id.clone();
        let window_for_events = window.clone();
        let wake: Rc<dyn Fn()> = Rc::new(move || {
            if frame_id_for_events.get() != 0 {
                return;
            }
            let Some(callback) = weak_callback_for_events.upgrade() else {
                return;
            };
            let callback_ref = callback.borrow();
            let Some(next_frame) = callback_ref.as_ref() else {
                return;
            };
            if let Ok(id) = window_for_events.request_animation_frame(next_frame.as_ref().unchecked_ref()) {
                frame_id_for_events.set(id);
            }
        });
        *wake_onload.borrow_mut() = Some(wake.clone());

        let mut event_handlers = Vec::new();
        for event_name in [
            "pointerdown",
            "pointermove",
            "pointerup",
            "pointercancel",
            "click",
            "transitionrun",
            "transitionend",
            "transitioncancel",
        ] {
            let wake_for_event = wake.clone();
            let handler = Closure::wrap(Box::new(move |_event: web_sys::Event| {
                wake_for_event();
            }) as Box<dyn FnMut(web_sys::Event)>);
            nav.add_event_listener_with_callback_and_bool(
                event_name,
                handler.as_ref().unchecked_ref(),
                true,
            )?;
            event_handlers.push(handler);
        }

        // Refresh the backdrop after the page transition, not during the navigation click.
        // This keeps the expensive DOM snapshot work out of the input/route-update critical path.
        if let Some(main_content) = window
            .document()
            .and_then(|document| document.query_selector(".main-content").ok().flatten())
        {
            let wake_for_page = wake.clone();
            let snapshot_for_page = snapshot_requested.clone();
            let page_animation_handler = Closure::wrap(Box::new(move |event: web_sys::Event| {
                let is_page_root = event
                    .target()
                    .and_then(|target| target.dyn_into::<Element>().ok())
                    .and_then(|element| element.get_attribute("class"))
                    .map(|class_name| {
                        class_name.split_whitespace().any(|class_name| {
                            matches!(class_name, "timer-view" | "content-page")
                        })
                    })
                    .unwrap_or(false);
                if is_page_root {
                    snapshot_for_page.set(true);
                    wake_for_page();
                }
            }) as Box<dyn FnMut(web_sys::Event)>);
            main_content.add_event_listener_with_callback(
                "animationend",
                page_animation_handler.as_ref().unchecked_ref(),
            )?;
            event_handlers.push(page_animation_handler);
        }

        let wake_for_resize = wake.clone();
        let snapshot_for_resize = snapshot_requested.clone();
        let resize_handler = Closure::wrap(Box::new(move |_event: web_sys::Event| {
            snapshot_for_resize.set(true);
            wake_for_resize();
        }) as Box<dyn FnMut(web_sys::Event)>);
        window.add_event_listener_with_callback(
            "resize",
            resize_handler.as_ref().unchecked_ref(),
        )?;
        event_handlers.push(resize_handler);

        if let Some(first_frame) = callback.borrow().as_ref() {
            frame_id.set(window.request_animation_frame(first_frame.as_ref().unchecked_ref())?);
        }

        Ok(Self {
            _animation: AnimationLoop {
                callback,
                frame_id,
                _event_handlers: event_handlers,
            },
        })
    }
}

#[component]
pub fn LiquidGlassCanvas() -> impl IntoView {
    let canvas_ref = NodeRef::<leptos::html::Canvas>::new();
    let controller: Rc<RefCell<Option<LiquidGlassController>>> = Rc::new(RefCell::new(None));
    Effect::new(move || {
        if controller.borrow().is_some() {
            return;
        }
        let Some(canvas) = canvas_ref.get() else {
            return;
        };
        let Some(nav) = canvas.parent_element() else {
            return;
        };

        match LiquidGlassController::start(canvas, nav.clone()) {
            Ok(glass_controller) => {
                *controller.borrow_mut() = Some(glass_controller);
            }
            Err(error) => {
                web_sys::console::warn_1(&JsValue::from_str(&format!(
                    "Sora Liquid Glass WebGL2 fallback: {error:?}"
                )));
            }
        }
    });


    view! {
        <canvas
            node_ref=canvas_ref
            class="mobile-nav-webgl-canvas"
            aria-hidden="true"
        />
    }
}

fn create_program(
    gl: &WebGl2RenderingContext,
    vertex_source: &str,
    fragment_source: &str,
) -> Result<WebGlProgram, JsValue> {
    let vertex = compile_shader(gl, WebGl2RenderingContext::VERTEX_SHADER, vertex_source)?;
    let fragment = compile_shader(gl, WebGl2RenderingContext::FRAGMENT_SHADER, fragment_source)?;
    let program = gl
        .create_program()
        .ok_or_else(|| JsValue::from_str("Could not create WebGL program"))?;
    gl.attach_shader(&program, &vertex);
    gl.attach_shader(&program, &fragment);
    gl.link_program(&program);

    if gl
        .get_program_parameter(&program, WebGl2RenderingContext::LINK_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(program)
    } else {
        Err(JsValue::from_str(
            &gl.get_program_info_log(&program).unwrap_or_else(|| "WebGL program link failed".to_string()),
        ))
    }
}

fn compile_shader(
    gl: &WebGl2RenderingContext,
    kind: u32,
    source: &str,
) -> Result<web_sys::WebGlShader, JsValue> {
    let shader = gl
        .create_shader(kind)
        .ok_or_else(|| JsValue::from_str("Could not create WebGL shader"))?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);

    if gl
        .get_shader_parameter(&shader, WebGl2RenderingContext::COMPILE_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(shader)
    } else {
        Err(JsValue::from_str(
            &gl.get_shader_info_log(&shader).unwrap_or_else(|| "WebGL shader compilation failed".to_string()),
        ))
    }
}

fn create_texture(gl: &WebGl2RenderingContext) -> Result<WebGlTexture, JsValue> {
    gl.create_texture()
        .ok_or_else(|| JsValue::from_str("Could not create WebGL texture"))
}

fn configure_texture(gl: &WebGl2RenderingContext, texture: &WebGlTexture) {
    gl.bind_texture(WebGl2RenderingContext::TEXTURE_2D, Some(texture));
    gl.tex_parameteri(
        WebGl2RenderingContext::TEXTURE_2D,
        WebGl2RenderingContext::TEXTURE_MIN_FILTER,
        WebGl2RenderingContext::LINEAR as i32,
    );
    gl.tex_parameteri(
        WebGl2RenderingContext::TEXTURE_2D,
        WebGl2RenderingContext::TEXTURE_MAG_FILTER,
        WebGl2RenderingContext::LINEAR as i32,
    );
    gl.tex_parameteri(
        WebGl2RenderingContext::TEXTURE_2D,
        WebGl2RenderingContext::TEXTURE_WRAP_S,
        WebGl2RenderingContext::CLAMP_TO_EDGE as i32,
    );
    gl.tex_parameteri(
        WebGl2RenderingContext::TEXTURE_2D,
        WebGl2RenderingContext::TEXTURE_WRAP_T,
        WebGl2RenderingContext::CLAMP_TO_EDGE as i32,
    );
}

fn render_frame(frame: &mut GlassFrame, timestamp: f64) -> bool {
    let bounds = frame.nav.get_bounding_client_rect();
    if bounds.width() <= 0.0 || bounds.height() <= 0.0 {
        return false;
    }

    let dpr = web_sys::window()
        .map(|window| window.device_pixel_ratio().clamp(1.0, 2.0))
        .unwrap_or(1.0);
    let width = (bounds.width() * dpr).round().max(1.0) as u32;
    let height = (bounds.height() * dpr).round().max(1.0) as u32;

    if width != frame.width || height != frame.height || (dpr - frame.dpr).abs() > 0.01 {
        frame.width = width;
        frame.height = height;
        frame.dpr = dpr;
        frame.canvas.set_width(width);
        frame.canvas.set_height(height);
        frame.gl.viewport(0, 0, width as i32, height as i32);

        frame.gl.bind_texture(
            WebGl2RenderingContext::TEXTURE_2D,
            Some(&frame.blurred_texture),
        );
        let _ = frame.gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            WebGl2RenderingContext::TEXTURE_2D,
            0,
            WebGl2RenderingContext::RGBA8 as i32,
            width as i32,
            height as i32,
            0,
            WebGl2RenderingContext::RGBA,
            WebGl2RenderingContext::UNSIGNED_BYTE,
            None,
        );
        frame.gl.bind_framebuffer(
            WebGl2RenderingContext::FRAMEBUFFER,
            Some(&frame.framebuffer),
        );
        frame.gl.framebuffer_texture_2d(
            WebGl2RenderingContext::FRAMEBUFFER,
            WebGl2RenderingContext::COLOR_ATTACHMENT0,
            WebGl2RenderingContext::TEXTURE_2D,
            Some(&frame.blurred_texture),
            0,
        );
        frame.gl.bind_framebuffer(WebGl2RenderingContext::FRAMEBUFFER, None);
    }

    let window = match web_sys::window() {
        Some(window) => window,
        None => return false,
    };
    let computed = match window.get_computed_style(&frame.nav) {
        Ok(Some(style)) => style,
        _ => return false,
    };

    frame.tint = css_color(&computed, "--surface", frame.tint);
    frame.accent = css_color(&computed, "--accent", frame.accent);
    let left = indicator_left(&computed);
    let target_x = (bounds.width() * (left as f64 + 10.0) / 100.0) as f32 * dpr as f32;
    let class_name = frame.nav.get_attribute("class").unwrap_or_default();
    let dragging = class_name.contains("mobile-nav-glass-moving");
    let drag_target = if dragging { 1.0_f32 } else { 0.0_f32 };

    let delta = if frame.last_frame <= 0.0 {
        0.016
    } else {
        ((timestamp - frame.last_frame) / 1000.0).clamp(0.0, 0.032) as f32
    };
    frame.last_frame = timestamp;

    if frame.reduced_motion {
        frame.current_x = target_x;
        frame.velocity_x = 0.0;
        frame.scale = 1.0;
    } else {
        let frequency = 20.0_f32;
        let damping = 0.84_f32;
        let acceleration = (target_x - frame.current_x) * frequency * frequency
            - 2.0 * damping * frequency * frame.velocity_x;
        frame.velocity_x += acceleration * delta;
        frame.current_x += frame.velocity_x * delta;
        frame.scale += (1.0 + drag_target * 0.075 - frame.scale) * (1.0 - (-delta * 18.0).exp());
    }

    if frame.snapshot_requested.replace(false) {
        let viewport_width = window
            .inner_width()
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or(bounds.width());
        let viewport_height = window
            .inner_height()
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or(bounds.height());
        frame.snapshot_canvas.set_width(width);
        frame.snapshot_canvas.set_height(height);
        if let Ok(svg) = snapshot_page_svg(
            &window,
            bounds.left(),
            bounds.top(),
            bounds.width(),
            bounds.height(),
            viewport_width,
            viewport_height,
            dpr,
        ) {
            frame.backdrop_ready.set(false);
            frame.image.set_src(&svg_data_url(&svg));
        }
    }

    if !frame.backdrop_ready.get() {
        frame.gl.clear_color(0.02, 0.03, 0.05, 0.0);
        frame.gl.clear(WebGl2RenderingContext::COLOR_BUFFER_BIT);
        // The snapshot load callback calls wake() when the texture is ready.
        // Do not burn a frame every refresh while waiting for the image.
        return false;
    }

    let gl = &frame.gl;
    gl.viewport(0, 0, frame.width as i32, frame.height as i32);

    if frame.backdrop_dirty.replace(false) {
        gl.bind_framebuffer(
            WebGl2RenderingContext::FRAMEBUFFER,
            Some(&frame.framebuffer),
        );
        gl.use_program(Some(&frame.blur.program));
        gl.active_texture(WebGl2RenderingContext::TEXTURE0);
        gl.bind_texture(
            WebGl2RenderingContext::TEXTURE_2D,
            Some(&frame.backdrop_texture),
        );
        if let Some(location) = &frame.blur.source {
            gl.uniform1i(Some(location), 0);
        }
        if let Some(location) = &frame.blur.direction {
            gl.uniform2f(Some(location), 1.0 / frame.width as f32, 0.0);
        }
        gl.draw_arrays(WebGl2RenderingContext::TRIANGLE_STRIP, 0, 4);
    
        gl.bind_framebuffer(WebGl2RenderingContext::FRAMEBUFFER, None);
    } else {
        gl.bind_framebuffer(WebGl2RenderingContext::FRAMEBUFFER, None);
    }
    gl.use_program(Some(&frame.glass.program));
    gl.active_texture(WebGl2RenderingContext::TEXTURE0);
    gl.bind_texture(
        WebGl2RenderingContext::TEXTURE_2D,
        Some(&frame.backdrop_texture),
    );
    gl.active_texture(WebGl2RenderingContext::TEXTURE1);
    gl.bind_texture(
        WebGl2RenderingContext::TEXTURE_2D,
        Some(&frame.blurred_texture),
    );

    if let Some(location) = &frame.glass.backdrop {
        gl.uniform1i(Some(location), 0);
    }
    if let Some(location) = &frame.glass.blurred {
        gl.uniform1i(Some(location), 1);
    }
    if let Some(location) = &frame.glass.resolution {
        gl.uniform2f(Some(location), frame.width as f32, frame.height as f32);
    }
    if let Some(location) = &frame.glass.lens_center {
        gl.uniform2f(
            Some(location),
            frame.current_x,
            frame.height as f32 - 32.0 * dpr as f32,
        );
    }
    if let Some(location) = &frame.glass.lens_half_size {
        gl.uniform2f(
            Some(location),
            (frame.width as f32 * 0.1 - 4.0 * dpr as f32).max(12.0) * frame.scale,
            (27.0 * dpr as f32).min(frame.height as f32 * 0.46) * frame.scale,
        );
    }
    if let Some(location) = &frame.glass.tint {
        gl.uniform3f(
            Some(location),
            frame.tint[0],
            frame.tint[1],
            frame.tint[2],
        );
    }
    if let Some(location) = &frame.glass.accent {
        gl.uniform3f(
            Some(location),
            frame.accent[0],
            frame.accent[1],
            frame.accent[2],
        );
    }
    if let Some(location) = &frame.glass.drag {
        gl.uniform1f(Some(location), if dragging { 1.0 } else { 0.0 });
    }
    if let Some(location) = &frame.glass.time {
        gl.uniform1f(
            Some(location),
            if frame.reduced_motion { 0.0 } else { (timestamp / 1000.0) as f32 },
        );
    }

    gl.clear_color(0.0, 0.0, 0.0, 0.0);
    gl.clear(WebGl2RenderingContext::COLOR_BUFFER_BIT);
    gl.draw_arrays(WebGl2RenderingContext::TRIANGLE_STRIP, 0, 4);

    if frame.reduced_motion {
        return false;
    }

    let target_scale = 1.0 + drag_target * 0.075;
    let position_is_moving = (target_x - frame.current_x).abs() > 0.15
        || frame.velocity_x.abs() > 0.15;
    let scale_is_moving = (target_scale - frame.scale).abs() > 0.001;
    dragging || position_is_moving || scale_is_moving
}

// Adapted from the DOM-to-canvas snapshot approach used by
// https://github.com/bilalgursen/liquid-glass (MIT).
// Computed styles must be serialized property-by-property: cssText on a
// getComputedStyle() result is empty in browsers that expose it as read-only.
fn computed_style_text(style: &CssStyleDeclaration) -> String {
    let mut declarations = String::new();

    for index in 0..style.length() {
        let property = style.item(index);
        if property.is_empty() {
            continue;
        }

        let value = style.get_property_value(&property).unwrap_or_default();
        if value.is_empty() {
            continue;
        }

        declarations.push_str(&property);
        declarations.push(':');
        declarations.push_str(&value);
        declarations.push(';');
    }

    declarations
}

fn inline_tree_styles(window: &Window, source: &Element, target: &Element) -> Result<(), JsValue> {
    let source_style = window
        .get_computed_style(source)?
        .ok_or_else(|| JsValue::from_str("Root element styles are unavailable"))?;
    target.set_attribute("style", &computed_style_text(&source_style))?;

    let source_nodes = source.query_selector_all("*")?;
    let target_nodes = target.query_selector_all("*")?;
    let node_count = source_nodes.length().min(target_nodes.length());

    for index in 0..node_count {
        let source_node = source_nodes
            .item(index)
            .ok_or_else(|| JsValue::from_str("Source snapshot node is unavailable"))?
            .dyn_into::<Element>()?;
        let target_node = target_nodes
            .item(index)
            .ok_or_else(|| JsValue::from_str("Cloned snapshot node is unavailable"))?
            .dyn_into::<Element>()?;

        if let Some(style) = window.get_computed_style(&source_node)? {
            target_node.set_attribute("style", &computed_style_text(&style))?;
        }
    }

    Ok(())
}

fn snapshot_page_svg(
    window: &Window,
    crop_left: f64,
    crop_top: f64,
    crop_width: f64,
    crop_height: f64,
    viewport_width: f64,
    viewport_height: f64,
    dpr: f64,
) -> Result<String, JsValue> {
    let document = window
        .document()
        .ok_or_else(|| JsValue::from_str("Document is unavailable"))?;
    // Limit snapshot work to the app surface instead of unrelated body nodes.
    let page_root = document
        .query_selector(".app-shell")?
        .ok_or_else(|| JsValue::from_str("Application shell is unavailable"))?;
    let clone = page_root.clone_node_with_deep(true)?.dyn_into::<Element>()?;
    inline_tree_styles(window, &page_root, &clone)?;

    if let Some(nav) = clone.query_selector(".mobile-bottom-nav")? {
        nav.set_attribute("style", "display:none !important;")?;
    }
    if let Some(canvas) = clone.query_selector(".mobile-nav-webgl-canvas")? {
        canvas.set_attribute("style", "display:none !important;")?;
    }

    let root_style = format!(
        "position:absolute !important;left:0 !important;top:0 !important;width:{viewport_width}px !important;height:{viewport_height}px !important;min-height:{viewport_height}px !important;max-height:{viewport_height}px !important;margin:0 !important;overflow:hidden !important;transform:none !important;pointer-events:none !important;"
    );
    let existing_style = clone.get_attribute("style").unwrap_or_default();
    clone.set_attribute("style", &format!("{existing_style};{root_style}"))?;

    let markup = js_sys::Reflect::get(clone.as_ref(), &JsValue::from_str("outerHTML"))?
        .as_string()
        .ok_or_else(|| JsValue::from_str("Could not serialize page snapshot"))?;

    let pixel_width = (crop_width * dpr).round().max(1.0);
    let pixel_height = (crop_height * dpr).round().max(1.0);
    Ok(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xhtml="http://www.w3.org/1999/xhtml" width="{pixel_width}" height="{pixel_height}" viewBox="0 0 {crop_width} {crop_height}"><foreignObject x="-{crop_left}" y="-{crop_top}" width="{viewport_width}" height="{viewport_height}"><div xmlns="http://www.w3.org/1999/xhtml" style="position:relative;width:{viewport_width}px;height:{viewport_height}px;overflow:hidden;">{markup}</div></foreignObject></svg>"#
    ))
}

fn svg_data_url(svg: &str) -> String {
    let mut encoded = String::with_capacity(svg.len() * 2);
    for byte in svg.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    format!("data:image/svg+xml;charset=utf-8,{encoded}")
}

fn indicator_left(style: &CssStyleDeclaration) -> f32 {
    style
        .get_property_value("--mobile-nav-indicator-left")
        .unwrap_or_default()
        .trim()
        .trim_end_matches('%')
        .parse::<f32>()
        .unwrap_or(0.0)
        .clamp(0.0, 80.0)
}

fn css_color(style: &CssStyleDeclaration, name: &str, fallback: [f32; 3]) -> [f32; 3] {
    let value = style.get_property_value(name).unwrap_or_default();
    let value = value.trim();
    let Some(hex) = value.strip_prefix('#') else {
        return fallback;
    };
    if hex.len() != 6 {
        return fallback;
    }

    let mut color = [0.0; 3];
    for (index, channel) in color.iter_mut().enumerate() {
        let start = index * 2;
        match u8::from_str_radix(&hex[start..start + 2], 16) {
            Ok(value) => *channel = value as f32 / 255.0,
            Err(_) => return fallback,
        }
    }
    color
}
