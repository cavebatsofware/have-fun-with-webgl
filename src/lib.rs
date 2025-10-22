use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{HtmlCanvasElement, KeyboardEvent, WebGlProgram, WebGlRenderingContext, WebGlShader};

#[derive(Clone, Copy)]
struct Hitbox {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

impl Hitbox {
    fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Hitbox {
            x,
            y,
            width,
            height,
        }
    }

    fn intersects(&self, other: &Hitbox) -> bool {
        self.x < other.x + other.width
            && self.x + self.width > other.x
            && self.y < other.y + other.height
            && self.y + self.height > other.y
    }
}

enum ObstacleType {
    EnergyBlock,
    ElectricalHazard,
}

struct Obstacle {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    obstacle_type: ObstacleType,
    hitbox: Hitbox,
    scored: bool,
}

impl Obstacle {
    fn new(x: f32, ground_y: f32, obstacle_type: ObstacleType) -> Self {
        let (width, height) = match obstacle_type {
            ObstacleType::EnergyBlock => (32.0, 32.0),
            ObstacleType::ElectricalHazard => (24.0, 48.0),
        };

        // Position obstacle so it sits on the ground
        let y = ground_y - height;

        Obstacle {
            x,
            y,
            width,
            height,
            hitbox: Hitbox::new(x, y, width, height),
            obstacle_type,
            scored: false,
        }
    }

    fn update(&mut self, delta_time: f32, speed_multiplier: f32) {
        const BASE_SCROLL_SPEED: f32 = 200.0;
        self.x -= BASE_SCROLL_SPEED * speed_multiplier * delta_time;
        self.hitbox.x = self.x;
    }

    fn is_off_screen(&self) -> bool {
        self.x + self.width < 0.0
    }
}

struct Player {
    x: f32,
    y: f32,
    velocity_y: f32,
    width: f32,
    height: f32,
    on_ground: bool,
    anim_time: f32,
    hitbox: Hitbox,
}

impl Player {
    fn new() -> Self {
        let x = 100.0;
        let y = 250.0;
        let width = 32.0;
        let height = 40.0;

        Player {
            x,
            y,
            velocity_y: 0.0,
            width,
            height,
            on_ground: true,
            anim_time: 0.0,
            hitbox: Hitbox::new(x, y, width, height),
        }
    }

    fn jump(&mut self) {
        if self.on_ground {
            self.velocity_y = -500.0; // Jump velocity
            self.on_ground = false;
        }
    }

    fn update(&mut self, delta_time: f32, ground_y: f32) {
        const GRAVITY: f32 = 1200.0;

        // Update animation timer
        self.anim_time += delta_time;

        if !self.on_ground {
            self.velocity_y += GRAVITY * delta_time;
        }

        self.y += self.velocity_y * delta_time;

        // Ground collision
        let player_bottom = self.y + self.height;
        if player_bottom >= ground_y {
            self.y = ground_y - self.height; // Position top so bottom is at ground
            self.velocity_y = 0.0;
            self.on_ground = true;
        }

        // Update hitbox
        self.hitbox.x = self.x;
        self.hitbox.y = self.y;
    }

    fn get_animation_frame(&self) -> i32 {
        // Running cycle: 4 frames, 0.08 seconds per frame
        ((self.anim_time / 0.08) % 4.0) as i32
    }
}

#[wasm_bindgen(start)]
pub fn start() -> Result<(), JsValue> {
    console_error_panic_hook::set_once();

    let window = web_sys::window().expect("no global window exists");
    let document = window.document().expect("should have a document");
    let canvas = document
        .get_element_by_id("canvas")
        .expect("should have a canvas element")
        .dyn_into::<HtmlCanvasElement>()?;

    let gl: WebGlRenderingContext = canvas
        .get_context("webgl")?
        .expect("failed to get webgl context")
        .dyn_into::<WebGlRenderingContext>()?;

    gl.enable(WebGlRenderingContext::BLEND);
    gl.blend_func(
        WebGlRenderingContext::SRC_ALPHA,
        WebGlRenderingContext::ONE_MINUS_SRC_ALPHA,
    );

    // Background grid shader
    let bg_vert_shader = compile_shader(
        &gl,
        WebGlRenderingContext::VERTEX_SHADER,
        r#"
        attribute vec2 position;
        void main() {
            gl_Position = vec4(position, 0.0, 1.0);
        }
        "#,
    )?;

    let bg_frag_shader = compile_shader(
        &gl,
        WebGlRenderingContext::FRAGMENT_SHADER,
        r#"
        precision mediump float;
        uniform vec2 resolution;
        uniform float time;

        void main() {
            vec2 uv = gl_FragCoord.xy / resolution;

            // Tron/Megaman colors
            vec3 cyan = vec3(0.0, 0.9, 1.0);
            vec3 darkBlue = vec3(0.0, 0.05, 0.15);
            vec3 white = vec3(1.0, 1.0, 1.0);

            // Create grid
            float gridSize = 40.0;
            float lineWidth = 0.05;

            // Animated grid lines
            float scrollOffset = time * 0.05;
            vec2 scrolledCoord = gl_FragCoord.xy + vec2(0.0, scrollOffset * gridSize);
            vec2 scrolledGrid = fract(scrolledCoord / gridSize);

            float grid_line = 0.0;
            if (scrolledGrid.x < lineWidth || scrolledGrid.y < lineWidth) {
                grid_line = 1.0;
            }

            // Stronger horizontal lines
            if (scrolledGrid.y < lineWidth * 2.0) {
                grid_line = 1.5;
            }

            // Background color
            vec3 color = mix(darkBlue, cyan, uv.y * 0.3);

            // Add grid glow
            color += cyan * grid_line * 0.5;

            // Add white highlights on horizontal lines
            if (scrolledGrid.y < lineWidth * 2.0) {
                color = mix(color, white, 0.3);
            }

            gl_FragColor = vec4(color, 1.0);
        }
        "#,
    )?;

    let bg_program = link_program(&gl, &bg_vert_shader, &bg_frag_shader)?;

    // Sprite/rectangle shader for characters
    let sprite_vert_shader = compile_shader(
        &gl,
        WebGlRenderingContext::VERTEX_SHADER,
        r#"
        attribute vec2 position;
        uniform vec2 resolution;
        uniform vec2 offset;
        uniform vec2 size;

        void main() {
            vec2 pixelPos = position * size + offset;
            vec2 clipSpace = (pixelPos / resolution) * 2.0 - 1.0;
            gl_Position = vec4(clipSpace.x, -clipSpace.y, 0.0, 1.0);
        }
        "#,
    )?;

    let sprite_frag_shader = compile_shader(
        &gl,
        WebGlRenderingContext::FRAGMENT_SHADER,
        r#"
        precision mediump float;
        uniform vec3 color;

        void main() {
            gl_FragColor = vec4(color, 1.0);
        }
        "#,
    )?;

    let sprite_program = link_program(&gl, &sprite_vert_shader, &sprite_frag_shader)?;

    // Background quad
    let bg_vertices: [f32; 12] = [
        -1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, -1.0, 1.0, 1.0,
    ];

    let bg_buffer = gl.create_buffer().ok_or("failed to create buffer")?;
    gl.bind_buffer(WebGlRenderingContext::ARRAY_BUFFER, Some(&bg_buffer));
    unsafe {
        let vert_array = js_sys::Float32Array::view(&bg_vertices);
        gl.buffer_data_with_array_buffer_view(
            WebGlRenderingContext::ARRAY_BUFFER,
            &vert_array,
            WebGlRenderingContext::STATIC_DRAW,
        );
    }

    // Sprite quad (0,0 to 1,1)
    let sprite_vertices: [f32; 12] = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0];

    let sprite_buffer = gl.create_buffer().ok_or("failed to create buffer")?;
    gl.bind_buffer(WebGlRenderingContext::ARRAY_BUFFER, Some(&sprite_buffer));
    unsafe {
        let vert_array = js_sys::Float32Array::view(&sprite_vertices);
        gl.buffer_data_with_array_buffer_view(
            WebGlRenderingContext::ARRAY_BUFFER,
            &vert_array,
            WebGlRenderingContext::STATIC_DRAW,
        );
    }

    // Player state
    let player = Rc::new(RefCell::new(Player::new()));
    // Ground level
    let ground_y = player.borrow().y + player.borrow().height;

    // Obstacles
    let obstacles: Rc<RefCell<Vec<Obstacle>>> = Rc::new(RefCell::new(Vec::new()));
    let mut next_spawn_time = 2.0; // Time until next obstacle spawn

    // Game state
    let lives = Rc::new(RefCell::new(3));
    let score = Rc::new(RefCell::new(0));
    let game_over = Rc::new(RefCell::new(false));
    let waiting_for_keypress = Rc::new(RefCell::new(false)); // Paused waiting for player to press a key
    let invincible_timer = Rc::new(RefCell::new(0.0f32)); // Invincibility after taking damage

    // Get HTML elements for updating counters and messages
    let lives_element = document
        .get_element_by_id("lives-count")
        .expect("lives-count element");
    let score_element = document
        .get_element_by_id("score-count")
        .expect("score-count element");
    let message_overlay = document
        .get_element_by_id("message-overlay")
        .expect("message-overlay element")
        .dyn_into::<web_sys::HtmlElement>()
        .expect("message-overlay should be HtmlElement");
    let message_text = document
        .get_element_by_id("message-text")
        .expect("message-text element");
    let message_subtext = document
        .get_element_by_id("message-subtext")
        .expect("message-subtext element");

    // Keyboard input
    let player_clone = player.clone();
    let game_over_clone = game_over.clone();
    let lives_clone = lives.clone();
    let score_clone = score.clone();
    let obstacles_clone = obstacles.clone();
    let invincible_timer_clone = invincible_timer.clone();
    let waiting_for_keypress_clone = waiting_for_keypress.clone();
    let lives_element_clone = lives_element.clone();
    let score_element_clone = score_element.clone();
    let message_overlay_clone = message_overlay.clone();

    let keydown_callback = Closure::wrap(Box::new(move |event: KeyboardEvent| {
        web_sys::console::log_1(&format!("Key pressed: {}", event.code()).into());

        // If waiting for keypress after death, any key resumes
        if *waiting_for_keypress_clone.borrow() {
            web_sys::console::log_1(&"Resuming from death".into());
            event.prevent_default();
            *waiting_for_keypress_clone.borrow_mut() = false;
            let _ = message_overlay_clone.class_list().remove_1("show");
            return;
        }

        // If game over, R key restarts
        if *game_over_clone.borrow() {
            web_sys::console::log_1(
                &format!(
                    "Game is over, checking for R key. Key: {}, Code: {}",
                    event.key(),
                    event.code()
                )
                .into(),
            );
            if event.key() == "r" || event.key() == "R" {
                web_sys::console::log_1(&"Restarting game!".into());
                event.prevent_default();
                // Restart the game
                *game_over_clone.borrow_mut() = false;
                *waiting_for_keypress_clone.borrow_mut() = false;
                *lives_clone.borrow_mut() = 3;
                *score_clone.borrow_mut() = 0;
                lives_element_clone.set_text_content(Some("3"));
                score_element_clone.set_text_content(Some("0"));
                obstacles_clone.borrow_mut().clear();
                *invincible_timer_clone.borrow_mut() = 0.0;
                let _ = message_overlay_clone.class_list().remove_1("show");

                // Reset player position
                let ground_y = 360.0;
                let player_height = player_clone.borrow().height;
                let mut player_mut = player_clone.borrow_mut();
                player_mut.y = ground_y - player_height;
                player_mut.velocity_y = 0.0;
                player_mut.on_ground = true;
            }
            return;
        }

        // Normal gameplay - space to jump
        if event.code() == "Space" {
            event.prevent_default();
            player_clone.borrow_mut().jump();
        }
    }) as Box<dyn FnMut(_)>);

    window
        .add_event_listener_with_callback("keydown", keydown_callback.as_ref().unchecked_ref())?;
    keydown_callback.forget();

    let performance = window
        .performance()
        .expect("performance should be available");

    // Clone references for the animation loop
    let gl = Rc::new(gl);
    let bg_program = Rc::new(bg_program);
    let sprite_program = Rc::new(sprite_program);
    let bg_buffer = Rc::new(bg_buffer);
    let sprite_buffer = Rc::new(sprite_buffer);

    // Animation loop
    let f = Rc::new(RefCell::new(None));
    let g = f.clone();

    let canvas_width = canvas.width() as f32;
    let canvas_height = canvas.height() as f32;

    let mut last_time = 0.0;

    *g.borrow_mut() = Some(Closure::wrap(Box::new(move || {
        let current_time = performance.now() / 1000.0;
        let delta_time = (current_time - last_time) as f32;
        let delta_time = delta_time.min(0.1); // Cap delta time

        if last_time > 0.0 && !*game_over.borrow() && !*waiting_for_keypress.borrow() {
            player.borrow_mut().update(delta_time, ground_y);

            // Update invincibility timer
            let mut invincible = invincible_timer.borrow_mut();
            if *invincible > 0.0 {
                *invincible -= delta_time;
            }
            drop(invincible);

            // Spawn obstacles
            next_spawn_time -= delta_time;
            if next_spawn_time <= 0.0 {
                let obstacle_type = if (current_time * 1000.0) as i32 % 2 == 0 {
                    ObstacleType::EnergyBlock
                } else {
                    ObstacleType::ElectricalHazard
                };

                obstacles.borrow_mut().push(Obstacle::new(
                    canvas_width + 50.0,
                    ground_y,
                    obstacle_type,
                ));

                // Decrease spawn time based on score (gets faster as score increases)
                // Every 3 points, reduce max spawn time by 0.2 seconds
                use js_sys::Math;
                let current_score = *score.borrow();
                let time_reduction = (current_score / 3) as f32 * 0.2;
                let max_time = (2.0 - time_reduction).max(0.5); // Don't go below 0.5 second range
                next_spawn_time = 1.0 + Math::random() as f32 * max_time;
            }

            // Calculate difficulty multipliers based on score
            let current_score = *score.borrow();
            // Speed increases by 5% every 10 points, capped at 1.5x (50% faster)
            let speed_multiplier = (1.0 + (current_score / 10) as f32 * 0.05).min(1.5);

            // Update obstacles and track score
            let player_x = player.borrow().x;
            let mut collision_detected = false;

            {
                let mut obs = obstacles.borrow_mut();

                for obstacle in obs.iter_mut() {
                    obstacle.update(delta_time, speed_multiplier);

                    // Check if obstacle just passed the player (score point)
                    if !obstacle.scored && obstacle.x + obstacle.width < player_x {
                        obstacle.scored = true;
                        *score.borrow_mut() += 1;
                        score_element.set_text_content(Some(&score.borrow().to_string()));
                    }
                }

                // Check collisions (only if not invincible)
                if *invincible_timer.borrow() <= 0.0 {
                    let player_hitbox = player.borrow().hitbox;
                    for obstacle in obs.iter() {
                        if player_hitbox.intersects(&obstacle.hitbox) {
                            collision_detected = true;
                            break;
                        }
                    }
                }

                // Remove off-screen obstacles
                obs.retain(|o| !o.is_off_screen());
            } // obs is dropped here

            // Handle collision after dropping obs borrow
            if collision_detected {
                let mut current_lives = lives.borrow_mut();
                if *current_lives > 0 {
                    *current_lives -= 1;
                    lives_element.set_text_content(Some(&current_lives.to_string()));

                    if *current_lives == 0 {
                        *game_over.borrow_mut() = true;
                        // Show game over message
                        message_text.set_text_content(Some("GAME OVER!"));
                        let final_score = score.borrow();
                        message_subtext.set_text_content(Some(&format!(
                            "Final Score: {} - Press R to Restart",
                            *final_score
                        )));
                        let _ = message_overlay.class_list().add_1("show");
                        web_sys::console::log_1(&"Game Over!".into());
                    } else {
                        drop(current_lives);
                        // Show death message and wait for keypress
                        message_text.set_text_content(Some("HIT!"));
                        let lives_remaining = lives.borrow();
                        message_subtext.set_text_content(Some(&format!(
                            "{} Lives Remaining - Press Any Key",
                            *lives_remaining
                        )));
                        drop(lives_remaining);
                        let _ = message_overlay.class_list().add_1("show");
                        *waiting_for_keypress.borrow_mut() = true;

                        // Reset player position and clear obstacles for retry
                        let player_height = player.borrow().height;
                        let mut player_mut = player.borrow_mut();
                        player_mut.y = ground_y - player_height;
                        player_mut.velocity_y = 0.0;
                        player_mut.on_ground = true;
                        drop(player_mut);
                        obstacles.borrow_mut().clear();
                        next_spawn_time = 2.0;
                        *invincible_timer.borrow_mut() = 1.5; // 1.5 seconds of invincibility
                    }
                }
            }
        }
        last_time = current_time;

        let player_ref = player.borrow();

        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(WebGlRenderingContext::COLOR_BUFFER_BIT);

        // Draw background grid
        gl.use_program(Some(&bg_program));
        gl.bind_buffer(WebGlRenderingContext::ARRAY_BUFFER, Some(&bg_buffer));

        let bg_position = gl.get_attrib_location(&bg_program, "position") as u32;
        gl.vertex_attrib_pointer_with_i32(
            bg_position,
            2,
            WebGlRenderingContext::FLOAT,
            false,
            0,
            0,
        );
        gl.enable_vertex_attrib_array(bg_position);

        let resolution_location = gl.get_uniform_location(&bg_program, "resolution");
        let time_location = gl.get_uniform_location(&bg_program, "time");

        gl.uniform2f(resolution_location.as_ref(), canvas_width, canvas_height);
        gl.uniform1f(time_location.as_ref(), current_time as f32);
        gl.draw_arrays(WebGlRenderingContext::TRIANGLES, 0, 6);

        // Helper function to draw a rectangle
        let draw_rect = |x: f32, y: f32, w: f32, h: f32, r: f32, g_color: f32, b: f32| {
            gl.use_program(Some(&sprite_program));
            gl.bind_buffer(WebGlRenderingContext::ARRAY_BUFFER, Some(&sprite_buffer));

            let sprite_position = gl.get_attrib_location(&sprite_program, "position") as u32;
            gl.vertex_attrib_pointer_with_i32(
                sprite_position,
                2,
                WebGlRenderingContext::FLOAT,
                false,
                0,
                0,
            );
            gl.enable_vertex_attrib_array(sprite_position);

            let sprite_resolution = gl.get_uniform_location(&sprite_program, "resolution");
            let sprite_offset = gl.get_uniform_location(&sprite_program, "offset");
            let sprite_size = gl.get_uniform_location(&sprite_program, "size");
            let sprite_color = gl.get_uniform_location(&sprite_program, "color");

            gl.uniform2f(sprite_resolution.as_ref(), canvas_width, canvas_height);
            gl.uniform2f(sprite_offset.as_ref(), x, y);
            gl.uniform2f(sprite_size.as_ref(), w, h);
            gl.uniform3f(sprite_color.as_ref(), r, g_color, b);
            gl.draw_arrays(WebGlRenderingContext::TRIANGLES, 0, 6);
        };

        // Draw ground platform
        draw_rect(0.0, ground_y, canvas_width, 3.0, 0.0, 1.0, 0.0); // Bright green line
        draw_rect(0.0, ground_y + 3.0, canvas_width, 2.0, 0.5, 1.0, 0.5); // Light green glow below

        // Draw Megaman-style character in side profile (facing right)
        let px = player_ref.x;
        let py = player_ref.y;
        let frame = if player_ref.on_ground {
            player_ref.get_animation_frame()
        } else {
            -1 // Special jump pose
        };

        // Head/helmet (rounded, facing right) - constant
        draw_rect(px + 8.0, py, 16.0, 14.0, 0.1, 0.4, 0.8); // Helmet
        draw_rect(px + 10.0, py + 2.0, 12.0, 10.0, 0.4, 0.75, 1.0); // Face area
        draw_rect(px + 18.0, py + 4.0, 6.0, 5.0, 0.0, 0.9, 1.0); // Visor
        draw_rect(px + 12.0, py - 2.0, 8.0, 3.0, 0.1, 0.4, 0.8); // Helmet crest

        // Body (blue armor) - constant
        draw_rect(px + 6.0, py + 14.0, 18.0, 16.0, 0.2, 0.6, 1.0);
        draw_rect(px + 8.0, py + 16.0, 14.0, 8.0, 0.3, 0.7, 1.0); // Chest detail

        if frame == -1 {
            // Jumping pose - different based on velocity
            let is_ascending = player_ref.velocity_y < -100.0;

            if is_ascending {
                // Ascending - arms up, legs tucked
                // Front arm extended up and forward
                draw_rect(px + 20.0, py + 10.0, 6.0, 8.0, 0.2, 0.6, 1.0);
                draw_rect(px + 24.0, py + 8.0, 6.0, 6.0, 0.15, 0.5, 0.9);

                // Back arm up
                draw_rect(px + 4.0, py + 10.0, 6.0, 8.0, 0.15, 0.5, 0.9);

                // Legs tucked up tight
                draw_rect(px + 10.0, py + 28.0, 8.0, 6.0, 0.1, 0.4, 0.8); // Front thigh tucked
                draw_rect(px + 12.0, py + 32.0, 6.0, 5.0, 0.9, 0.9, 0.9); // Front boot

                draw_rect(px + 4.0, py + 26.0, 7.0, 6.0, 0.1, 0.4, 0.8); // Back thigh
                draw_rect(px + 2.0, py + 30.0, 6.0, 5.0, 0.9, 0.9, 0.9); // Back boot
            } else {
                // Descending/falling - arms down, legs extending
                // Front arm forward and down
                draw_rect(px + 22.0, py + 18.0, 8.0, 6.0, 0.2, 0.6, 1.0);
                draw_rect(px + 26.0, py + 22.0, 6.0, 6.0, 0.15, 0.5, 0.9);

                // Back arm down at side
                draw_rect(px + 2.0, py + 20.0, 6.0, 8.0, 0.15, 0.5, 0.9);

                // Legs extending down for landing
                draw_rect(px + 14.0, py + 30.0, 7.0, 8.0, 0.1, 0.4, 0.8); // Front thigh extending
                draw_rect(px + 16.0, py + 36.0, 5.0, 5.0, 0.9, 0.9, 0.9); // Front boot

                draw_rect(px + 6.0, py + 30.0, 6.0, 8.0, 0.1, 0.4, 0.8); // Back thigh
                draw_rect(px + 5.0, py + 36.0, 5.0, 5.0, 0.9, 0.9, 0.9); // Back boot
            }
        } else {
            // Running animation - 4 frames
            match frame {
                0 | 2 => {
                    // Frames 0 and 2: arms in neutral/opposite positions
                    let arm_offset = if frame == 0 { 0.0 } else { 2.0 };

                    // Front arm
                    draw_rect(px + 20.0 + arm_offset, py + 16.0, 8.0, 6.0, 0.2, 0.6, 1.0);
                    draw_rect(px + 24.0 + arm_offset, py + 20.0, 6.0, 6.0, 0.15, 0.5, 0.9);

                    // Back arm
                    draw_rect(px + 4.0 - arm_offset, py + 18.0, 6.0, 8.0, 0.15, 0.5, 0.9);

                    // Legs - alternating running pose
                    if frame == 0 {
                        // Front leg forward, back leg back
                        draw_rect(px + 16.0, py + 30.0, 6.0, 8.0, 0.1, 0.4, 0.8);
                        draw_rect(px + 18.0, py + 36.0, 5.0, 4.0, 0.9, 0.9, 0.9);

                        draw_rect(px + 4.0, py + 30.0, 6.0, 8.0, 0.1, 0.4, 0.8);
                        draw_rect(px + 3.0, py + 36.0, 5.0, 4.0, 0.9, 0.9, 0.9);
                    } else {
                        // Front leg back, back leg forward
                        draw_rect(px + 12.0, py + 30.0, 6.0, 8.0, 0.1, 0.4, 0.8);
                        draw_rect(px + 13.0, py + 36.0, 5.0, 4.0, 0.9, 0.9, 0.9);

                        draw_rect(px + 8.0, py + 30.0, 6.0, 8.0, 0.1, 0.4, 0.8);
                        draw_rect(px + 8.0, py + 36.0, 5.0, 4.0, 0.9, 0.9, 0.9);
                    }
                }
                _ => {
                    // Frames 1 and 3: transition positions
                    // Arms
                    draw_rect(px + 21.0, py + 16.0, 8.0, 6.0, 0.2, 0.6, 1.0);
                    draw_rect(px + 25.0, py + 20.0, 6.0, 6.0, 0.15, 0.5, 0.9);
                    draw_rect(px + 3.0, py + 18.0, 6.0, 8.0, 0.15, 0.5, 0.9);

                    // Legs - mid-stride
                    draw_rect(px + 14.0, py + 30.0, 6.0, 8.0, 0.1, 0.4, 0.8);
                    draw_rect(px + 15.0, py + 36.0, 5.0, 4.0, 0.9, 0.9, 0.9);

                    draw_rect(px + 6.0, py + 30.0, 6.0, 8.0, 0.1, 0.4, 0.8);
                    draw_rect(px + 5.0, py + 36.0, 5.0, 4.0, 0.9, 0.9, 0.9);
                }
            }
        }

        // Draw obstacles
        let obs = obstacles.borrow();
        for obstacle in obs.iter() {
            match obstacle.obstacle_type {
                ObstacleType::EnergyBlock => {
                    // Cyan energy block
                    draw_rect(
                        obstacle.x,
                        obstacle.y,
                        obstacle.width,
                        obstacle.height,
                        0.0,
                        0.7,
                        0.9,
                    );
                    // Inner bright core
                    draw_rect(
                        obstacle.x + 4.0,
                        obstacle.y + 4.0,
                        obstacle.width - 8.0,
                        obstacle.height - 8.0,
                        0.0,
                        0.95,
                        1.0,
                    );
                    // Border glow
                    draw_rect(
                        obstacle.x + 2.0,
                        obstacle.y + 2.0,
                        obstacle.width - 4.0,
                        2.0,
                        0.5,
                        1.0,
                        1.0,
                    );
                }
                ObstacleType::ElectricalHazard => {
                    // Vertical electrical beam/hazard
                    let pulse = ((current_time as f32 * 5.0).sin() * 0.5 + 0.5) * 0.3 + 0.7;

                    // Main beam (magenta/pink energy)
                    draw_rect(
                        obstacle.x + 4.0,
                        obstacle.y,
                        obstacle.width - 8.0,
                        obstacle.height,
                        0.9 * pulse,
                        0.1,
                        0.9 * pulse,
                    );

                    // Core bright line
                    draw_rect(
                        obstacle.x + 10.0,
                        obstacle.y,
                        4.0,
                        obstacle.height,
                        1.0,
                        0.3,
                        1.0,
                    );

                    // Base platform
                    draw_rect(
                        obstacle.x,
                        obstacle.y + obstacle.height,
                        obstacle.width,
                        4.0,
                        0.2,
                        0.2,
                        0.3,
                    );
                }
            }
        }

        request_animation_frame(f.borrow().as_ref().unwrap());
    }) as Box<dyn FnMut()>));

    request_animation_frame(g.borrow().as_ref().unwrap());

    web_sys::console::log_1(&"Jump with SPACE!".into());
    Ok(())
}

fn compile_shader(
    gl: &WebGlRenderingContext,
    shader_type: u32,
    source: &str,
) -> Result<WebGlShader, String> {
    let shader = gl
        .create_shader(shader_type)
        .ok_or_else(|| String::from("Unable to create shader object"))?;
    gl.shader_source(&shader, source);
    gl.compile_shader(&shader);

    if gl
        .get_shader_parameter(&shader, WebGlRenderingContext::COMPILE_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(shader)
    } else {
        Err(gl
            .get_shader_info_log(&shader)
            .unwrap_or_else(|| String::from("Unknown error creating shader")))
    }
}

fn link_program(
    gl: &WebGlRenderingContext,
    vert_shader: &WebGlShader,
    frag_shader: &WebGlShader,
) -> Result<WebGlProgram, String> {
    let program = gl
        .create_program()
        .ok_or_else(|| String::from("Unable to create shader object"))?;

    gl.attach_shader(&program, vert_shader);
    gl.attach_shader(&program, frag_shader);
    gl.link_program(&program);

    if gl
        .get_program_parameter(&program, WebGlRenderingContext::LINK_STATUS)
        .as_bool()
        .unwrap_or(false)
    {
        Ok(program)
    } else {
        Err(gl
            .get_program_info_log(&program)
            .unwrap_or_else(|| String::from("Unknown error creating program object")))
    }
}

fn request_animation_frame(f: &Closure<dyn FnMut()>) {
    web_sys::window()
        .unwrap()
        .request_animation_frame(f.as_ref().unchecked_ref())
        .expect("should register `requestAnimationFrame` OK");
}
