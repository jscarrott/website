use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    io,
    rc::Rc,
};

mod generated_content;
mod sail;
mod sea;
mod toys;
use generated_content::{self as gc, PROFILE};

use ratzilla::{
    CanvasBackend, WebEventHandler, WebGl2Backend, WebRenderer,
    backend::{
        canvas::CanvasBackendOptions,
        webgl2::{FontAtlasConfig, WebGl2BackendOptions},
    },
    error::Error as RatzillaError,
    event::{KeyCode, MouseButton, MouseEventKind},
    event::{KeyEvent, MouseEvent},
    ratatui::{
        backend::{Backend, ClearType, WindowSize},
        buffer::Cell as BufferCell,
        layout::Size,
        prelude::*,
        widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph, Wrap},
    },
    web_sys::{
        self, WheelEvent,
        wasm_bindgen::{JsCast, JsValue, convert::FromWasmAbi, prelude::Closure},
    },
};
use unicode_width::UnicodeWidthStr;

/// The bundled font declared in the generated page's @font-face rules.
const FONT_FAMILY: &str = "JetBrains Mono";
/// Element the terminal canvas is mounted in; index.html sizes it to the viewport.
const ROOT_ID: &str = "terminal-root";

// Nord palette ----------------------------------------------------------------
const NORD0: Color = Color::Rgb(46, 52, 64); // polar night (background)
const NORD3: Color = Color::Rgb(76, 86, 106);
const SECONDARY: Color = Color::Rgb(163, 179, 200); // hints and dates
const NORD4: Color = Color::Rgb(216, 222, 233); // snow storm (dim)
const NORD6: Color = Color::Rgb(236, 239, 244); // snow storm (body text)
const FROST: Color = Color::Rgb(136, 192, 208); // Nord8 (headings)
const TEAL: Color = Color::Rgb(143, 188, 187); // Nord7
const BUTTON: Color = Color::Rgb(67, 76, 94); // Nord2

/// Resolve a content `accent` name (set in the markdown frontmatter) to a Nord
/// aurora colour.
fn accent_color(name: &str) -> Color {
    match name {
        "yellow" => Color::Rgb(235, 203, 139), // Nord13
        "green" => Color::Rgb(163, 190, 140),  // Nord14
        "blue" => Color::Rgb(129, 161, 193),   // Nord9
        "purple" => Color::Rgb(180, 142, 173), // Nord15
        "teal" => TEAL,
        "red" => Color::Rgb(191, 97, 106),     // Nord11
        "orange" => Color::Rgb(208, 135, 112), // Nord12
        _ => FROST,
    }
}

#[derive(Copy, Debug, Clone, PartialEq)]
enum Screen {
    Welcome,
    About,
    Experience,
    Skills,
    Education,
    Projects,
    Leadership,
}

impl Screen {
    fn all() -> [Screen; 6] {
        [
            Screen::About,
            Screen::Experience,
            Screen::Skills,
            Screen::Education,
            Screen::Projects,
            Screen::Leadership,
        ]
    }

    fn title(&self) -> &'static str {
        match self {
            Screen::Welcome => "Welcome",
            Screen::About => "About",
            Screen::Experience => "Experience",
            Screen::Skills => "Skills",
            Screen::Education => "Education",
            Screen::Projects => "Projects",
            Screen::Leadership => "Technical Leadership",
        }
    }

    /// URL fragment for the section (`#experience`); the welcome screen has none.
    fn slug(&self) -> Option<&'static str> {
        match self {
            Screen::Welcome => None,
            Screen::About => Some("about"),
            Screen::Experience => Some("experience"),
            Screen::Skills => Some("skills"),
            Screen::Education => Some("education"),
            Screen::Projects => Some("projects"),
            Screen::Leadership => Some("leadership"),
        }
    }

    fn from_slug(slug: &str) -> Option<Screen> {
        Screen::all().into_iter().find(|s| s.slug() == Some(slug))
    }

    /// Heading shown at the top of the section.
    fn heading(&self) -> &'static str {
        match self {
            Screen::About => "About Me",
            Screen::Experience => "Professional Experience",
            Screen::Skills => "Technical Skills",
            Screen::Education => "Education & Training",
            Screen::Projects => "Projects & Contributions",
            Screen::Leadership => self.title(),
            Screen::Welcome => "Welcome",
        }
    }
}

/// The drill-down entries for a section, if it is entry-based.
fn section_entries(screen: Screen) -> Option<&'static [gc::Entry]> {
    match screen {
        Screen::Experience => Some(gc::EXPERIENCE),
        Screen::Education => Some(gc::EDUCATION),
        Screen::Projects => Some(gc::PROJECTS),
        _ => None,
    }
}

/// Depth within an entry-based section.
#[derive(Copy, Clone, PartialEq)]
enum Level {
    List,   // choose a role
    Detail, // choose a highlight (bullet) within the role
    Focus,  // read one highlight in full
}

struct App {
    screen: Screen,
    selected_menu: usize,   // highlighted item on the welcome menu
    selected_entry: usize,  // highlighted role in a section list
    selected_bullet: usize, // highlighted highlight in the detail view
    level: Level,
    scroll: u16, // vertical scroll offset for focus / long content
    helm: bool,  // full-screen sailboat demo, opened from an entry with `demo: sail`
}

impl App {
    fn new() -> Self {
        Self {
            screen: Screen::Welcome,
            selected_menu: 0,
            selected_entry: 0,
            selected_bullet: 0,
            level: Level::List,
            scroll: 0,
            helm: false,
        }
    }

    fn is_section(&self) -> bool {
        section_entries(self.screen).is_some()
    }

    fn entries_len(&self) -> usize {
        section_entries(self.screen).map_or(0, <[_]>::len)
    }

    fn current_entry(&self) -> Option<&'static gc::Entry> {
        section_entries(self.screen).and_then(|e| e.get(self.selected_entry))
    }

    fn bullets_len(&self) -> usize {
        self.current_entry().map_or(0, |e| e.bullets.len())
    }

    fn next_menu(&mut self) {
        self.selected_menu = (self.selected_menu + 1) % Screen::all().len();
    }

    fn prev_menu(&mut self) {
        let n = Screen::all().len();
        self.selected_menu = (self.selected_menu + n - 1) % n;
    }

    fn select_current_menu(&mut self) {
        self.goto_section(Screen::all()[self.selected_menu]);
    }

    fn goto_section(&mut self, screen: Screen) {
        self.screen = screen;
        if let Some(i) = Screen::all().iter().position(|s| *s == screen) {
            self.selected_menu = i;
        }
        self.selected_entry = 0;
        self.selected_bullet = 0;
        self.level = Level::List;
        self.scroll = 0;
        self.helm = false;
    }

    fn open_entry(&mut self, index: usize) {
        if index < self.entries_len() {
            self.selected_entry = index;
            self.selected_bullet = 0;
            self.level = Level::Detail;
            self.scroll = 0;
            self.helm = false;
        }
    }

    fn open_bullet(&mut self, index: usize) {
        if index < self.bullets_len() {
            self.selected_bullet = index;
            self.level = Level::Focus;
            self.scroll = 0;
        }
    }

    /// Step the selection within the active list (roles or highlights).
    fn step_selection(&mut self, forward: bool) {
        let n = match self.level {
            Level::List => self.entries_len(),
            Level::Detail => self.bullets_len(),
            Level::Focus => return,
        };
        if n == 0 {
            return;
        }
        let sel = match self.level {
            Level::List => &mut self.selected_entry,
            Level::Detail => &mut self.selected_bullet,
            Level::Focus => return,
        };
        *sel = if forward {
            (*sel + 1) % n
        } else {
            (*sel + n - 1) % n
        };
    }

    /// One step down (`forward`) or up, shared by ↑/↓ and the mouse wheel: moves
    /// the menu or list selection, or scrolls a reading view.
    fn step(&mut self, forward: bool, scroll_max: u16) {
        if self.helm {
            return;
        }
        if self.screen == Screen::Welcome {
            if forward {
                self.next_menu();
            } else {
                self.prev_menu();
            }
        } else if self.is_scroll_view() {
            self.scroll = if forward {
                (self.scroll + 1).min(scroll_max)
            } else {
                self.scroll.saturating_sub(1)
            };
        } else {
            self.step_selection(forward);
        }
    }

    /// True on the highlights view of an entry that has the sailboat demo.
    fn has_demo(&self) -> bool {
        self.level == Level::Detail && self.current_entry().is_some_and(|e| e.demo == "sail")
    }

    fn open_helm(&mut self) {
        if self.has_demo() {
            self.helm = true;
        }
    }

    fn open_demo(&mut self) {
        if self.screen == Screen::Welcome {
            self.goto_section(Screen::Projects);
        }
        let demo =
            section_entries(self.screen).and_then(|e| e.iter().position(|e| e.demo == "sail"));
        if let Some(i) = demo {
            self.open_entry(i);
            self.open_helm();
        }
    }

    /// The deep link for the current view, without the leading `#`:
    /// `experience`, `experience/razorsecure`, or `experience/razorsecure/2`
    /// (1-based highlight), plus `projects/<demo entry>/helm` for the sailboat
    /// demo. Empty on the welcome screen.
    fn route(&self) -> String {
        let Some(screen) = self.screen.slug() else {
            return String::new();
        };
        match (self.current_entry(), self.level) {
            (Some(e), Level::Detail) if self.helm => format!("{screen}/{}/helm", e.slug),
            (Some(e), Level::Detail) => format!("{screen}/{}", e.slug),
            (Some(e), Level::Focus) => format!("{screen}/{}/{}", e.slug, self.selected_bullet + 1),
            _ => screen.to_string(),
        }
    }

    /// Navigate to a deep link, going as deep as the route stays valid (an
    /// unknown entry lands on the section's list rather than failing).
    fn apply_route(&mut self, route: &str) {
        self.go_home();
        let mut parts = route
            .trim_start_matches('#')
            .split('/')
            .filter(|p| !p.is_empty());
        let Some(screen) = parts.next().and_then(Screen::from_slug) else {
            return;
        };
        self.goto_section(screen);
        let Some(entries) = section_entries(screen) else {
            return;
        };
        let Some(i) = parts
            .next()
            .and_then(|slug| entries.iter().position(|e| e.slug == slug))
        else {
            return;
        };
        self.open_entry(i);
        match parts.next() {
            Some("helm") => self.open_helm(),
            Some(n) => {
                if let Some(n) = n.parse::<usize>().ok().filter(|n| *n >= 1) {
                    self.open_bullet(n - 1);
                }
            }
            None => {}
        }
    }

    /// Step back one level: focus -> detail -> list -> home.
    fn back(&mut self) {
        if self.helm {
            self.helm = false;
        } else if self.is_section() {
            match self.level {
                Level::Focus => {
                    self.level = Level::Detail;
                    self.scroll = 0;
                }
                Level::Detail => self.level = Level::List,
                Level::List => self.go_home(),
            }
        } else if self.screen != Screen::Welcome {
            self.go_home();
        }
    }

    fn go_home(&mut self) {
        *self = App::new();
    }

    /// Move the selection to whatever the pointer is over. Only single-row
    /// items follow the pointer: multi-line highlights can be partly clipped,
    /// and selecting one would scroll the list out from under the cursor.
    fn hover(&mut self, action: ClickAction) {
        match action {
            ClickAction::Goto(s) => {
                if let Some(i) = Screen::all().iter().position(|x| *x == s) {
                    self.selected_menu = i;
                }
            }
            ClickAction::OpenEntry(i) => self.selected_entry = i,
            ClickAction::OpenBullet(_)
            | ClickAction::OpenDemo
            | ClickAction::Toy(_)
            | ClickAction::Back
            | ClickAction::Home
            | ClickAction::PlainView
            | ClickAction::DownloadCv(_)
            | ClickAction::Steer(_)
            | ClickAction::Autopilot => {}
        }
    }

    fn activate(&mut self, action: ClickAction) {
        match action {
            ClickAction::Goto(s) => self.goto_section(s),
            ClickAction::OpenEntry(i) => self.open_entry(i),
            ClickAction::OpenBullet(i) => self.open_bullet(i),
            ClickAction::OpenDemo => self.open_demo(),
            ClickAction::Back => self.back(),
            ClickAction::Home => self.go_home(),
            // Toys, the helm and the view switch are handled by the mouse
            // handler, which owns the state they act on.
            ClickAction::Toy(_)
            | ClickAction::PlainView
            | ClickAction::DownloadCv(_)
            | ClickAction::Steer(_)
            | ClickAction::Autopilot => {}
        }
    }

    /// True when the active view displays scrollable text.
    fn is_scroll_view(&self) -> bool {
        if self.is_section() {
            self.level == Level::Focus
        } else {
            self.screen != Screen::Welcome
        }
    }
}

/// An interactive region recorded during render, hit-tested on mouse click.
#[derive(Copy, Clone)]
enum ClickAction {
    Goto(Screen),
    OpenEntry(usize),
    OpenBullet(usize),
    /// Open the section's demo entry straight at the helm.
    OpenDemo,
    Toy(toys::Toy),
    // Footer buttons, so everything works by touch as well as by key.
    Back,
    Home,
    PlainView,
    DownloadCv(&'static str),
    Steer(i8),
    Autopilot,
}

type Regions = RefCell<Vec<(Rect, ClickAction)>>;

/// The active view, read from `<html data-view>` (set by the page's inline
/// script). In "plain" mode the static HTML CV is shown instead of the terminal.
fn view_mode() -> Option<String> {
    web_sys::window()?
        .document()?
        .document_element()?
        .get_attribute("data-view")
}

fn main() {
    std::panic::set_hook(Box::new(console_error_panic_hook::hook));

    // In "plain" view (the visitor's choice) the static HTML CV is shown, so
    // don't start the terminal or its render loop at all.
    if view_mode().as_deref() == Some("plain") {
        return;
    }

    // The WebGL2 backend rasterises glyphs from the page font on demand, so wait
    // for both weights first — otherwise the cell size is measured (and glyphs are
    // cached) using the browser's fallback monospace font.
    wasm_bindgen_futures::spawn_local(async {
        load_fonts().await;
        start().expect("failed to start terminal");
    });
}

async fn load_fonts() {
    use web_sys::js_sys::{Array, Promise};

    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    // The atlas caches each character separately. If bold arrives after the
    // first frame, a single heading can mix fallback and JetBrains Mono glyphs.
    // Start both requests together and allow either weight to fail offline.
    let fonts = document.fonts();
    let face = format!("{}px \"{FONT_FAMILY}\"", font_size());
    let loads = Array::of2(&fonts.load(&face), &fonts.load(&format!("bold {face}")));
    let _ = wasm_bindgen_futures::JsFuture::from(Promise::all_settled(&loads)).await;
}

/// Terminal font size: smaller on phones so a useful number of columns fit
/// (about 48 on a 390px-wide screen).
fn font_size() -> f32 {
    let width = web_sys::window()
        .and_then(|w| w.inner_width().ok())
        .and_then(|v| v.as_f64())
        .unwrap_or(1024.0);
    if width < 600.0 { 13.0 } else { 16.0 }
}

/// Create the backend and hand it to the app. WebGL2 is ratzilla's recommended
/// backend (GPU-rendered, full emoji support, clickable URLs); Canvas 2D is kept
/// as a fallback for browsers without WebGL2.
fn start() -> io::Result<()> {
    let webgl = WebGl2Backend::new_with_options(
        WebGl2BackendOptions::new()
            .grid_id(ROOT_ID)
            .font_atlas_config(FontAtlasConfig::dynamic(&[FONT_FAMILY], font_size()))
            .canvas_padding_color(NORD0)
            // Let index.html's CSS size the canvas to the viewport; the backend
            // then re-measures it every frame, so window resizes just work.
            .disable_auto_css_resize()
            .enable_hyperlinks(),
    );
    match webgl {
        Ok(backend) => run(Terminal::new(WideGlyphFix::new(backend))?, false),
        Err(e) => {
            web_sys::console::warn_1(&format!("WebGL2 unavailable ({e}); using canvas").into());
            // Ratzilla mounts the canvas before requesting a WebGL2 context.
            // Leaving it in place pushes the fallback below the viewport.
            if let Some(canvas) = terminal_canvas() {
                canvas.remove();
            }
            let mut backend =
                CanvasBackend::new_with_options(CanvasBackendOptions::new().grid_id(ROOT_ID))?;
            backend.set_background_color(NORD0);
            configure_canvas_font();
            run(Terminal::new(WideGlyphFix::new(backend))?, true)
        }
    }
}

/// Ratzilla's 2D fallback draws into 10×19 CSS pixel cells with a 16px font.
/// Match the display density without changing the grid or input coordinates.
fn configure_canvas_font() {
    if let Some(canvas) = terminal_canvas()
        && let Ok(Some(context)) = canvas.get_context("2d")
        && let Ok(context) = context.dyn_into::<web_sys::CanvasRenderingContext2d>()
    {
        let scale = web_sys::window().map_or(1.0, |w| w.device_pixel_ratio());
        if scale > 1.0 {
            canvas.set_width((f64::from(canvas.width()) * scale).round() as u32);
            canvas.set_height((f64::from(canvas.height()) * scale).round() as u32);
            // Resizing resets the context, including Ratzilla's text baseline.
            let _ = context.scale(scale, scale);
            context.set_text_baseline("top");
        }
        context.set_font(&format!("16px \"{FONT_FAMILY}\", monospace"));
    }
}

/// Works around ghosting between ratatui 0.30 and ratzilla's WebGL2 backend.
/// beamterm draws a wide glyph (emoji) as two half-glyphs, the right half in
/// the next cell, but when a narrow symbol later replaces the wide one,
/// ratatui's diff doesn't resend that next cell (real terminals clear it
/// themselves) — so half an emoji lingers on screen. This remembers where wide
/// glyphs were drawn and also blanks the trailing cell when one is replaced.
struct WideGlyphFix<B> {
    inner: B,
    wide: HashSet<(u16, u16)>,
}

impl<B> WideGlyphFix<B> {
    fn new(inner: B) -> Self {
        Self {
            inner,
            wide: HashSet::new(),
        }
    }
}

impl<B: Backend> Backend for WideGlyphFix<B> {
    type Error = B::Error;

    fn draw<'a, I>(&mut self, content: I) -> Result<(), Self::Error>
    where
        I: Iterator<Item = (u16, u16, &'a BufferCell)>,
    {
        let cols = self.inner.size()?.width;
        let content: Vec<_> = content.collect();
        // Blank cells to send, each right after the cell that displaced a
        // wide glyph, so a genuine update to the trailing cell later in the
        // same batch still wins.
        let blanks: Vec<Option<BufferCell>> = content
            .iter()
            .map(|&(x, y, cell)| {
                if cell.symbol().width() >= 2 {
                    self.wide.insert((x, y));
                    None
                } else if self.wide.remove(&(x, y)) && x + 1 < cols {
                    let mut blank = BufferCell::EMPTY;
                    blank.set_style(cell.style());
                    Some(blank)
                } else {
                    None
                }
            })
            .collect();
        let merged = content
            .iter()
            .zip(&blanks)
            .flat_map(|(&(x, y, cell), blank)| {
                std::iter::once((x, y, cell)).chain(blank.as_ref().map(|b| (x + 1, y, b)))
            });
        self.inner.draw(merged)
    }

    fn clear(&mut self) -> Result<(), Self::Error> {
        self.wide.clear();
        self.inner.clear()
    }

    fn clear_region(&mut self, clear_type: ClearType) -> Result<(), Self::Error> {
        self.wide.clear();
        self.inner.clear_region(clear_type)
    }

    fn append_lines(&mut self, n: u16) -> Result<(), Self::Error> {
        self.inner.append_lines(n)
    }
    fn hide_cursor(&mut self) -> Result<(), Self::Error> {
        self.inner.hide_cursor()
    }
    fn show_cursor(&mut self) -> Result<(), Self::Error> {
        self.inner.show_cursor()
    }
    fn get_cursor_position(&mut self) -> Result<Position, Self::Error> {
        self.inner.get_cursor_position()
    }
    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> Result<(), Self::Error> {
        self.inner.set_cursor_position(position)
    }
    fn size(&self) -> Result<Size, Self::Error> {
        self.inner.size()
    }
    fn window_size(&mut self) -> Result<WindowSize, Self::Error> {
        self.inner.window_size()
    }
    fn flush(&mut self) -> Result<(), Self::Error> {
        self.inner.flush()
    }
}

impl<B: WebEventHandler> WebEventHandler for WideGlyphFix<B> {
    fn on_mouse_event<F>(&mut self, callback: F) -> Result<(), RatzillaError>
    where
        F: FnMut(MouseEvent) + 'static,
    {
        self.inner.on_mouse_event(callback)
    }
    fn clear_mouse_events(&mut self) {
        self.inner.clear_mouse_events()
    }
    fn on_key_event<F>(&mut self, callback: F) -> Result<(), RatzillaError>
    where
        F: FnMut(KeyEvent) + 'static,
    {
        self.inner.on_key_event(callback)
    }
    fn clear_key_events(&mut self) {
        self.inner.clear_key_events()
    }
}

/// Give the terminal canvas keyboard focus; ratzilla listens for keys on the
/// canvas itself rather than the whole document.
fn focus_terminal() {
    if let Some(canvas) = terminal_canvas() {
        let _ = canvas.focus();
    }
}

fn terminal_canvas() -> Option<web_sys::HtmlCanvasElement> {
    web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| {
            d.query_selector(&format!("#{ROOT_ID} canvas"))
                .ok()
                .flatten()
        })
        .and_then(|el| el.dyn_into::<web_sys::HtmlCanvasElement>().ok())
}

/// Keys only reach ratzilla while the canvas has focus, and the browser can
/// move focus to `<body>` behind our back (e.g. a fragment navigation from the
/// address bar resets it after our `popstate` handler runs). When nothing else
/// has focus, take it back and forward the key to the canvas.
fn forward_stray_keys(event: web_sys::KeyboardEvent) {
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let stray = document
        .active_element()
        .is_none_or(|el| matches!(el.tag_name().as_str(), "BODY" | "HTML"));
    let Some(canvas) = terminal_canvas().filter(|_| stray) else {
        return;
    };
    event.prevent_default();
    let _ = canvas.focus();
    let init = web_sys::KeyboardEventInit::new();
    init.set_key(&event.key());
    init.set_code(&event.code());
    init.set_shift_key(event.shift_key());
    init.set_ctrl_key(event.ctrl_key());
    init.set_alt_key(event.alt_key());
    // Not bubbling: ratzilla listens on the canvas itself, and a bubbling copy
    // would re-enter this (non-reentrant) window listener.
    if let Ok(copy) = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init) {
        let _ = canvas.dispatch_event(&copy);
    }
}

fn current_hash() -> String {
    web_sys::window()
        .and_then(|w| w.location().hash().ok())
        .unwrap_or_default()
}

/// Record the current view in the URL. Each navigation becomes a history
/// entry, so the browser's back button steps back through the CV; selection
/// changes don't alter the route and so don't add entries.
fn push_route(app: &App) {
    set_route(app, true);
}

fn set_route(app: &App, push: bool) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let route = app.route();
    if current_hash().trim_start_matches('#') == route {
        return;
    }
    let url = if route.is_empty() {
        // Drop the fragment entirely rather than leaving a bare `#`.
        let loc = window.location();
        loc.pathname().unwrap_or_default() + &loc.search().unwrap_or_default()
    } else {
        format!("#{route}")
    };
    if let Ok(history) = window.history() {
        let _ = if push {
            history.push_state_with_url(&JsValue::NULL, "", Some(&url))
        } else {
            history.replace_state_with_url(&JsValue::NULL, "", Some(&url))
        };
    }
}

/// Attach a DOM event listener for the lifetime of the page.
fn listen<E: FromWasmAbi + 'static>(
    target: &web_sys::EventTarget,
    event: &str,
    handler: impl FnMut(E) + 'static,
) {
    let closure = Closure::<dyn FnMut(E)>::new(handler);
    let _ = target.add_event_listener_with_callback(event, closure.as_ref().unchecked_ref());
    closure.forget();
}

/// Turns scroll distances (wheel deltas, finger drags) into the same steps as
/// ↑/↓, accumulating so many small deltas and a few large ones feel alike.
#[derive(Default)]
struct Scroller {
    pending: f64,
}

impl Scroller {
    /// Pixels per step in a reading view (one line).
    const LINE_PX: f64 = 20.0;

    /// `item_px` is the distance per step in menus and lists, which move a
    /// whole item at a time.
    fn push(&mut self, app: &mut App, delta_px: f64, item_px: f64, scroll_max: u16) {
        let per_step = if app.is_scroll_view() {
            Self::LINE_PX
        } else {
            item_px
        };
        self.pending += delta_px;
        while self.pending.abs() >= per_step {
            app.step(self.pending > 0.0, scroll_max);
            self.pending -= per_step.copysign(self.pending);
        }
    }
}

/// Mouse-wheel / trackpad scrolling, which neither ratzilla backend reports.
fn wheel_handler(app: Rc<RefCell<App>>, scroll_max: Rc<Cell<u16>>) -> impl FnMut(WheelEvent) {
    let mut scroller = Scroller::default();
    move |ev: WheelEvent| {
        ev.prevent_default();
        let delta = match ev.delta_mode() {
            WheelEvent::DOM_DELTA_LINE => ev.delta_y() * Scroller::LINE_PX,
            WheelEvent::DOM_DELTA_PAGE => ev.delta_y() * Scroller::LINE_PX * 20.0,
            _ => ev.delta_y(),
        };
        scroller.push(
            &mut app.borrow_mut(),
            delta,
            3.0 * Scroller::LINE_PX,
            scroll_max.get(),
        );
    }
}

/// Swipe-to-scroll on touch screens: dragging a finger up scrolls down, like a
/// page. (The canvas has `touch-action: none`, so the browser itself neither
/// scrolls nor zooms; a tap still arrives as a click.)
fn listen_touch(root: &web_sys::EventTarget, app: Rc<RefCell<App>>, scroll_max: Rc<Cell<u16>>) {
    #[derive(Default)]
    struct Drag {
        last_y: Option<f64>,
        scroller: Scroller,
    }
    let drag = Rc::new(RefCell::new(Drag::default()));
    let first_y = |ev: &web_sys::TouchEvent| ev.touches().get(0).map(|t| f64::from(t.client_y()));
    listen(root, "touchstart", {
        let drag = drag.clone();
        move |ev: web_sys::TouchEvent| drag.borrow_mut().last_y = first_y(&ev)
    });
    listen(root, "touchmove", {
        let drag = drag.clone();
        move |ev: web_sys::TouchEvent| {
            let Some(y) = first_y(&ev) else {
                return;
            };
            let drag = &mut *drag.borrow_mut();
            if let Some(prev) = drag.last_y.replace(y) {
                drag.scroller.push(
                    &mut app.borrow_mut(),
                    prev - y,
                    2.0 * Scroller::LINE_PX,
                    scroll_max.get(),
                );
            }
        }
    });
    listen(root, "touchend", move |_: web_sys::TouchEvent| {
        drag.borrow_mut().last_y = None;
    });
}

/// Switch to the plain HTML view (remembered for next time).
fn switch_to_plain() {
    let Some(window) = web_sys::window() else {
        return;
    };
    if let Ok(Some(storage)) = window.local_storage() {
        let _ = storage.set_item("cvView", "plain");
    }
    let _ = window.location().reload();
}

/// The PDF CV, compiled from cv.typ and published next to the site by CI.
const DARK_CV_PDF: &str = "John-Scarrott-CV-Dark.pdf";
const CV_PDF: &str = "John-Scarrott-CV.pdf";

/// Open the PDF CV in a new tab, where it can be read or saved.
fn open_cv_pdf(path: &str) {
    if let Some(window) = web_sys::window() {
        let _ = window.open_with_url_and_target(path, "_blank");
    }
}

/// Frame timing for the animations, from the browser's monotonic clock.
struct Clock {
    performance: Option<web_sys::Performance>,
    start: f64,
    last: Cell<f64>,
    reduced_motion: bool,
}

impl Clock {
    fn new() -> Self {
        let window = web_sys::window();
        let performance = window.as_ref().and_then(|w| w.performance());
        let now = performance.as_ref().map_or(0.0, |p| p.now());
        let reduced_motion = window
            .and_then(|w| {
                w.match_media("(prefers-reduced-motion: reduce)")
                    .ok()
                    .flatten()
            })
            .is_some_and(|m| m.matches());
        Self {
            performance,
            start: now,
            last: Cell::new(now),
            reduced_motion,
        }
    }

    /// Seconds since the last frame (capped, so a backgrounded tab doesn't make
    /// the boat jump on return) and seconds since start.
    fn tick(&self) -> (f64, f64) {
        let now = self.performance.as_ref().map_or(0.0, |p| p.now());
        let dt = ((now - self.last.replace(now)) / 1000.0).clamp(0.0, 0.1);
        (dt, (now - self.start) / 1000.0)
    }
}

fn run<B>(mut terminal: Terminal<B>, canvas_2d: bool) -> io::Result<()>
where
    B: Backend + WebEventHandler + 'static,
{
    let app = Rc::new(RefCell::new(App::new()));
    let regions: Rc<Regions> = Rc::new(RefCell::new(Vec::new()));
    // Maximum scroll offset for the current view, computed each render so the
    // key handler can clamp downward scrolling at the bottom of the content.
    let scroll_max: Rc<Cell<u16>> = Rc::new(Cell::new(0));
    // The toys (and the sailboat demo) keep running whichever screen is
    // showing, so each is mid-flow rather than restarting when it's opened.
    let toys = Rc::new(RefCell::new(toys::Toys::new()));

    // Open whatever the URL points at (normalising a stale or mistyped link to
    // the view actually shown), and follow the browser's back/forward —
    // re-focusing the terminal, which history navigation can blur.
    app.borrow_mut().apply_route(&current_hash());
    set_route(&app.borrow(), false);
    listen(&web_sys::window().expect("window"), "popstate", {
        let app = app.clone();
        move |_: web_sys::Event| {
            app.borrow_mut().apply_route(&current_hash());
            focus_terminal();
        }
    });

    if let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.get_element_by_id(ROOT_ID))
    {
        listen(
            &root,
            "wheel",
            wheel_handler(app.clone(), scroll_max.clone()),
        );
        listen_touch(&root, app.clone(), scroll_max.clone());
    }

    terminal.on_key_event({
        let app = app.clone();
        let scroll_max = scroll_max.clone();
        let toys = toys.clone();
        move |key_event| {
            let mut app = app.borrow_mut();
            if app.helm {
                let sim = &mut toys.borrow_mut().sail;
                // Shift for fine helm adjustments.
                let step = if key_event.shift { 2.0 } else { 10.0 };
                match key_event.code {
                    KeyCode::Left | KeyCode::Char('h' | 'a' | 'H' | 'A') => sim.steer(-step),
                    KeyCode::Right | KeyCode::Char('l' | 'd' | 'L' | 'D') => sim.steer(step),
                    KeyCode::Char(' ') | KeyCode::Enter => sim.toggle_autopilot(),
                    KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('q') => app.back(),
                    _ => {}
                }
                push_route(&app);
                return;
            }
            match key_event.code {
                KeyCode::Char('d' | 'D')
                    if matches!(app.screen, Screen::Welcome | Screen::Projects) =>
                {
                    app.open_demo()
                }
                KeyCode::Char('q') => app.go_home(),
                KeyCode::Esc | KeyCode::Backspace | KeyCode::Left | KeyCode::Char('h') => {
                    app.back()
                }
                KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Right | KeyCode::Char('l') => {
                    if app.screen == Screen::Welcome {
                        app.select_current_menu();
                    } else if app.is_section() {
                        match app.level {
                            Level::List => {
                                let i = app.selected_entry;
                                app.open_entry(i);
                            }
                            Level::Detail => {
                                let i = app.selected_bullet;
                                app.open_bullet(i);
                            }
                            Level::Focus => {}
                        }
                    }
                }
                KeyCode::Down | KeyCode::Char('j') => app.step(true, scroll_max.get()),
                KeyCode::Up | KeyCode::Char('k') => app.step(false, scroll_max.get()),
                KeyCode::PageDown if app.is_scroll_view() => {
                    app.scroll = (app.scroll + 10).min(scroll_max.get());
                }
                KeyCode::PageUp if app.is_scroll_view() => {
                    app.scroll = app.scroll.saturating_sub(10);
                }
                KeyCode::Home if app.is_scroll_view() => app.scroll = 0,
                KeyCode::End if app.is_scroll_view() => app.scroll = scroll_max.get(),
                KeyCode::Char('1') => app.goto_section(Screen::About),
                KeyCode::Char('2') => app.goto_section(Screen::Experience),
                KeyCode::Char('3') => app.goto_section(Screen::Skills),
                KeyCode::Char('4') => app.goto_section(Screen::Education),
                KeyCode::Char('5') => app.goto_section(Screen::Projects),
                KeyCode::Char('6') => app.goto_section(Screen::Leadership),
                _ => {}
            }
            push_route(&app);
        }
    })?;

    // Mouse events arrive in terminal grid coordinates, so they can be
    // hit-tested directly against the regions recorded during the last render.
    terminal.on_mouse_event({
        let app = app.clone();
        let regions = regions.clone();
        let toys = toys.clone();
        move |ev| {
            let regions = regions.borrow();
            let pos = Position::new(ev.col, ev.row);
            let hit = regions.iter().find(|(rect, _)| rect.contains(pos)).copied();
            let mut app = app.borrow_mut();
            match ev.kind {
                MouseEventKind::Moved => {
                    if let Some((_, action)) = hit {
                        app.hover(action);
                    }
                }
                // ButtonUp rather than SingleClick: the WebGL2 backend only
                // reports raw button transitions.
                MouseEventKind::ButtonUp(MouseButton::Left) => {
                    match hit {
                        Some((rect, ClickAction::Toy(toy))) => {
                            toys.borrow_mut()
                                .poke(toy, ev.col - rect.x, ev.row - rect.y);
                        }
                        Some((_, ClickAction::Steer(dir))) => {
                            toys.borrow_mut().sail.steer(f64::from(dir) * 10.0);
                        }
                        Some((_, ClickAction::Autopilot)) => {
                            toys.borrow_mut().sail.toggle_autopilot()
                        }
                        Some((_, ClickAction::PlainView)) => switch_to_plain(),
                        Some((_, ClickAction::DownloadCv(path))) => open_cv_pdf(path),
                        Some((_, action)) => app.activate(action),
                        // A click on the text of a reading view (focus / About /
                        // Skills) steps back one level.
                        None if app.is_scroll_view() => app.back(),
                        None => {}
                    }
                    push_route(&app);
                }
                _ => {}
            }
        }
    })?;

    focus_terminal();
    // The terminal has its own Plain view button; tell the page so it can hide
    // its fallback one (kept visible only if the terminal never starts).
    if let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let _ = root.set_attribute("data-terminal", "ready");
    }
    listen(
        &web_sys::window().expect("window"),
        "keydown",
        forward_stray_keys,
    );

    let clock = Clock::new();
    terminal.draw_web(move |f| {
        let (dt, t) = clock.tick();
        let mut toys = toys.borrow_mut();
        // With reduced motion requested, the sea and the toys hold still (the
        // sailboat demo still sails: it's something the visitor chose to open).
        let app = app.borrow();
        if !clock.reduced_motion || app.screen != Screen::Welcome {
            toys.step(dt, !clock.reduced_motion);
        }
        let sea_t = if clock.reduced_motion { 0.0 } else { t };
        ui(f, &app, &regions, &scroll_max, &mut toys, sea_t);
        // Canvas 2D paints one cell at a time, clipping double-width icons.
        // Keep the existing layout and hit regions, including the spacer cell.
        if canvas_2d {
            for cell in &mut f.buffer_mut().content {
                let icon = match cell.symbol() {
                    "📧" => "@",
                    "🌐" => "~",
                    "💼" => ">",
                    "📱" => "#",
                    "📍" => "+",
                    "⛵" => "▲",
                    "🏠" | "🏭" => "H",
                    "🚀" | "🚁" | "🚆" => ">",
                    "🎓" | "📖" => "=",
                    "🔌" | "⚡" => "~",
                    "💻" | "⚙️" | "🔧" => "*",
                    _ => continue,
                };
                cell.set_symbol(icon);
            }
        }
    });

    Ok(())
}

// Scroll bookkeeping ----------------------------------------------------------

/// Plain text of a line (concatenated span contents), for wrap measurement.
fn line_text(line: &Line) -> String {
    line.spans.iter().map(|s| s.content.as_ref()).collect()
}

/// Word-wrap `text` to `width` columns, approximating ratatui's
/// `Wrap { trim: true }`. Words longer than the line are hard-broken.
fn wrap_text(text: &str, width: u16) -> Vec<String> {
    if width == 0 {
        return vec![text.to_string()];
    }
    let width = width as usize;
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut cur_len = 0usize; // char count of `cur`

    for word in text.split_whitespace() {
        let wlen = word.chars().count();
        if cur_len != 0 && cur_len + 1 + wlen > width {
            out.push(std::mem::take(&mut cur));
            cur_len = 0;
        }
        if cur_len == 0 {
            if wlen > width {
                let chars: Vec<char> = word.chars().collect();
                let mut start = 0;
                while chars.len() - start > width {
                    out.push(chars[start..start + width].iter().collect());
                    start += width;
                }
                cur = chars[start..].iter().collect();
                cur_len = chars.len() - start;
            } else {
                cur.push_str(word);
                cur_len = wlen;
            }
        } else {
            cur.push(' ');
            cur.push_str(word);
            cur_len += 1 + wlen;
        }
    }
    if !cur.is_empty() || out.is_empty() {
        out.push(cur);
    }
    out
}

/// Number of rows a single source line occupies once word-wrapped to `width`.
fn wrap_count(text: &str, width: u16) -> u16 {
    wrap_text(text, width).len() as u16
}

/// Total wrapped height of a block of lines at the given width.
fn wrapped_height(lines: &[Line], width: u16) -> u16 {
    lines.iter().fold(0u16, |acc, l| {
        acc.saturating_add(wrap_count(&line_text(l), width))
    })
}

/// Render a scrollable paragraph, publishing the clamped max scroll so the key
/// handler can stop at the bottom. Returns nothing; writes into `area`.
fn render_scrollable(
    f: &mut Frame<'_>,
    area: Rect,
    lines: Vec<Line>,
    scroll: u16,
    scroll_max: &Cell<u16>,
) {
    let max = wrapped_height(&lines, area.width).saturating_sub(area.height);
    scroll_max.set(max);
    panel(f, area);
    f.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: true })
            .scroll((scroll.min(max), 0))
            .style(Style::default().fg(NORD6)),
        area,
    );
}

// Rendering -------------------------------------------------------------------

fn ui(
    f: &mut Frame<'_>,
    app: &App,
    regions: &Regions,
    scroll_max: &Cell<u16>,
    toys: &mut toys::Toys,
    t: f64,
) {
    regions.borrow_mut().clear();
    scroll_max.set(0);

    // The sea fills the screen; content panels are drawn opaque over it.
    let area = f.area();
    sea::render(f.buffer_mut(), area, t);

    if app.helm {
        render_helm(f, app, regions, &toys.sail);
        return;
    }
    match app.screen {
        Screen::Welcome => render_welcome(f, app, regions, toys),
        Screen::About => render_about(f, app, regions, scroll_max, toys),
        Screen::Skills | Screen::Leadership => render_skills(f, app, regions, scroll_max, toys),
        _ => match app.level {
            Level::List => render_list(f, app, regions, toys),
            Level::Detail => render_detail(f, app, regions, toys),
            Level::Focus => render_focus(f, app, regions, scroll_max),
        },
    }
}

/// Three-row scaffold (title, body, footer) shared by every content screen.
fn content_layout(area: Rect) -> [Rect; 3] {
    let parts = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(2),
        ])
        .split(area);
    [parts[0], parts[1], parts[2]]
}

/// Blank `area` to the plain background, so a panel drawn there sits on top of
/// the sea rather than letting it show through around the text.
fn panel(f: &mut Frame<'_>, area: Rect) {
    f.render_widget(Clear, area);
    f.render_widget(Block::default().style(Style::default().bg(NORD0)), area);
}

/// The toy that lives on a section's screen, with its panel title. On
/// Experience it follows the highlighted role (and, for Helitune, the
/// highlighted highlight).
fn section_toy(app: &App) -> Option<(toys::Toy, &'static str)> {
    let helitune = app.current_entry().is_some_and(|e| e.slug == "helitune");
    let plant_monitoring = app.level != Level::List
        && app
            .current_entry()
            .and_then(|e| e.bullets.get(app.selected_bullet))
            .is_some_and(|b| b.lead.contains("condition monitoring"));
    match app.screen {
        Screen::About => Some((
            toys::Toy::Lighthouse,
            " North Devon light · click for the foghorn ",
        )),
        Screen::Experience if helitune && plant_monitoring => Some((
            toys::Toy::Turbine,
            " 🏭 Turbine protection · click to add unbalance ",
        )),
        Screen::Experience if helitune => Some((
            toys::Toy::Rotor,
            " 🚁 Rotor track & balance · click to apply a fix ",
        )),
        Screen::Experience => Some((
            toys::Toy::Train,
            " 🚆 On-train IDS · click to inject a bad frame ",
        )),
        Screen::Skills => Some((toys::Toy::Ferris, " Ferris · click for a skill ")),
        Screen::Education => Some((toys::Toy::Life, " Game of Life · click to drop a glider ")),
        Screen::Projects | Screen::Welcome | Screen::Leadership => None,
    }
}

/// Draw a section's toy (or, for Projects, the sailboat chart) in a panel and
/// make it clickable.
fn toy_panel(f: &mut Frame<'_>, area: Rect, app: &App, regions: &Regions, toys: &mut toys::Toys) {
    panel(f, area);
    if matches!(app.screen, Screen::Projects | Screen::Welcome) {
        sail::render(
            f,
            area,
            &toys.sail,
            if area.width >= 52 {
                " ⛵ Sailboat · click or press D to take the helm "
            } else {
                " Sailboat · tap or press D "
            },
            true,
        );
        regions.borrow_mut().push((area, ClickAction::OpenDemo));
        return;
    }
    let Some((toy, title)) = section_toy(app) else {
        return;
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(TEAL))
        .title(title)
        .title_style(Style::default().fg(TEAL));
    let inner = block.inner(area);
    f.render_widget(block, area);
    toys.render(toy, f.buffer_mut(), inner);
    regions.borrow_mut().push((inner, ClickAction::Toy(toy)));
}

/// Split a reading view's body into text plus a toy column, when the screen
/// is wide enough to spare one.
fn with_toy_column(body: Rect) -> (Rect, Option<Rect>) {
    if body.width >= 100 {
        let [text, toy] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(44)])
            .spacing(2)
            .areas(body);
        (text, Some(toy))
    } else if body.height >= 36 {
        // Phones: the toy goes under the text instead.
        let [text, toy] = Layout::vertical([Constraint::Fill(1), Constraint::Length(14)])
            .spacing(1)
            .areas(body);
        (text, Some(toy))
    } else {
        (body, None)
    }
}

fn title_bar(f: &mut Frame<'_>, area: Rect, title: &str) {
    panel(f, area);
    let widget = Paragraph::new(title)
        .wrap(Wrap { trim: true })
        .style(Style::default().fg(FROST).add_modifier(Modifier::BOLD))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::BOTTOM)
                .border_style(Style::default().fg(FROST)),
        );
    f.render_widget(widget, area);
}

/// Buttons shown on every content screen.
const NAV_BUTTONS: [(&str, ClickAction); 3] = [
    ("‹ Back", ClickAction::Back),
    ("⌂ Home", ClickAction::Home),
    ("≡ Plain view", ClickAction::PlainView),
];

/// Footer: a row of buttons (touch screens have no keys), with the keyboard
/// hint underneath when it fits.
fn footer(
    f: &mut Frame<'_>,
    area: Rect,
    hint: &str,
    buttons: &[(&str, ClickAction)],
    regions: &Regions,
) {
    if area.height == 0 {
        return;
    }
    let labels: Vec<String> = buttons
        .iter()
        .map(|(label, _)| format!(" {label} "))
        .collect();
    let total =
        labels.iter().map(|l| l.width()).sum::<usize>() + 2 * labels.len().saturating_sub(1);
    let mut x = area.x + area.width.saturating_sub(total as u16) / 2;
    for (label, (_, action)) in labels.iter().zip(buttons) {
        let w = label.width() as u16;
        if x + w > area.right() {
            break;
        }
        let rect = Rect::new(x, area.y, w, 1);
        f.render_widget(
            Paragraph::new(label.as_str()).style(Style::default().fg(NORD6).bg(BUTTON)),
            rect,
        );
        regions.borrow_mut().push((rect, *action));
        x += w + 2;
    }
    if area.height > 1 && hint.width() <= usize::from(area.width) {
        f.render_widget(
            Paragraph::new(hint)
                .style(Style::default().fg(SECONDARY))
                .alignment(Alignment::Center),
            Rect::new(area.x, area.y + 1, area.width, 1),
        );
    }
}

fn link(url: String) -> Span<'static> {
    Span::styled(
        url,
        Style::default()
            .fg(FROST)
            .add_modifier(Modifier::UNDERLINED),
    )
}

fn render_welcome(f: &mut Frame<'_>, app: &App, regions: &Regions, toys: &mut toys::Toys) {
    let area = f.area();

    // Contact details sit on two lines, or stack one per line on phones.
    let header_width = area.width.saturating_sub(4).max(1);
    let mut header_lines = vec![
        Line::from(PROFILE.name).style(Style::default().fg(FROST).add_modifier(Modifier::BOLD)),
    ];
    let role_style = Style::default().fg(Color::Rgb(235, 203, 139));
    if PROFILE.position.width() > usize::from(header_width) {
        for part in PROFILE.position.split(" · ") {
            for line in wrap_text(part, header_width) {
                header_lines.push(Line::from(line).style(role_style));
            }
        }
    } else {
        header_lines.push(Line::from(PROFILE.position).style(role_style));
    }
    for line in wrap_text(PROFILE.tagline, header_width) {
        header_lines.push(Line::from(line).style(Style::default().fg(NORD4)));
    }
    // Full https:// URLs so the WebGL2 backend makes them clickable.
    let homepage = link(format!("https://{}", PROFILE.homepage));
    let github = link(format!("https://{}", PROFILE.github));
    if area.width < 84 {
        header_lines.extend([
            Line::from(format!("📧 {}", PROFILE.email)),
            Line::from(vec![Span::raw("🌐 "), homepage]),
            Line::from(vec![Span::raw("💼 "), github]),
            Line::from(format!("📱 {}", PROFILE.phone)),
            Line::from(format!("📍 {}", PROFILE.location)),
        ]);
    } else {
        header_lines.extend([
            Line::from(vec![
                Span::raw(format!("📧 {}  🌐 ", PROFILE.email)),
                homepage,
                Span::raw("  💼 "),
                github,
            ]),
            Line::from(format!("📱 {}  📍 {}", PROFILE.phone, PROFILE.location)),
        ]);
    }
    // On short displays, shrink the margins before clipping any menu items.
    let screens = Screen::all();
    let menu_rows = screens.len() as u16 + 2;
    let max_header = area.height.saturating_sub(menu_rows + 3);
    let text_rows = header_lines.len() as u16;
    let padding = (max_header.saturating_sub(text_rows) / 2).min(2);
    let header_rows = (text_rows + 2 * padding).min(max_header);
    // Explicit base colour: unstyled spans would otherwise keep the sea's dim fg.
    let header_text = Text::from(header_lines).style(Style::default().fg(NORD6));

    let main_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(header_rows),
            Constraint::Min(menu_rows),
            Constraint::Length(3),
        ])
        .split(area);

    panel(f, main_layout[0]);
    f.render_widget(
        header_text.centered(),
        main_layout[0].inner(Margin {
            horizontal: 2,
            vertical: padding,
        }),
    );

    let menu_items: Vec<ListItem> = screens
        .iter()
        .enumerate()
        .map(|(i, screen)| {
            let number = format!(" {}. ", i + 1);
            ListItem::new(Line::from(vec![
                Span::styled(number, Style::default().fg(Color::Rgb(235, 203, 139))),
                Span::styled(screen.title(), Style::default().fg(NORD6)),
            ]))
        })
        .collect();

    let menu_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(TEAL))
        .title(" Navigation ")
        .title_style(Style::default().fg(TEAL).add_modifier(Modifier::BOLD));

    let body = main_layout[1].inner(Margin {
        horizontal: 2,
        vertical: u16::from(main_layout[1].height >= menu_rows + 2),
    });
    let width = body.width.min(76);
    let menu_area = Rect::new(
        body.x + (body.width - width) / 2,
        body.y,
        width,
        body.height.min(menu_rows),
    );
    let top = menu_area.bottom() + 1;
    let height = body.bottom().saturating_sub(top).min(18);
    if width >= 30 && height >= 8 {
        let chart = Rect::new(menu_area.x, top, width, height);
        toy_panel(f, chart, app, regions, toys);
    }

    let inner = menu_block.inner(menu_area);
    panel(f, menu_area);
    {
        let mut regs = regions.borrow_mut();
        for (i, screen) in screens.iter().enumerate() {
            if (i as u16) < inner.height {
                regs.push((
                    Rect::new(inner.x, inner.y + i as u16, inner.width, 1),
                    ClickAction::Goto(*screen),
                ));
            }
        }
    }

    let mut state = ListState::default();
    state.select(Some(app.selected_menu));
    let menu = List::new(menu_items)
        .block(menu_block)
        .highlight_style(
            Style::default()
                .fg(NORD0)
                .bg(FROST)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▶");
    f.render_stateful_widget(menu, menu_area, &mut state);

    let labels = if main_layout[2].width >= 52 {
        ["CV (PDF)", "Nord Dark (PDF)", "≡ Plain view"]
    } else {
        ["CV", "Dark PDF", "Plain"]
    };

    footer(
        f,
        main_layout[2].inner(Margin {
            horizontal: 2,
            vertical: 0,
        }),
        "↑↓/Click Select • Enter Open • 1-6 Jump • Q Home",
        &[
            (labels[0], ClickAction::DownloadCv(CV_PDF)),
            (labels[1], ClickAction::DownloadCv(DARK_CV_PDF)),
            (labels[2], ClickAction::PlainView),
        ],
        regions,
    );
}

/// ListState scrolls by item, but pointer events arrive in terminal rows.
fn register_rows(
    regions: &Regions,
    inner: Rect,
    offset: usize,
    heights: &[u16],
    action: fn(usize) -> ClickAction,
) {
    let mut y = inner.y;
    let mut regs = regions.borrow_mut();
    for (i, &height) in heights.iter().enumerate().skip(offset) {
        if y >= inner.bottom() {
            break;
        }
        let visible = height.min(inner.bottom() - y);
        regs.push((Rect::new(inner.x, y, inner.width, visible), action(i)));
        y += visible;
    }
}

fn render_list(f: &mut Frame<'_>, app: &App, regions: &Regions, toys: &mut toys::Toys) {
    let entries = section_entries(app.screen).unwrap_or(&[]);
    let [title_area, body_area, footer_area] = content_layout(f.area());
    title_bar(f, title_area, app.screen.heading());

    let content = body_area.inner(Margin {
        horizontal: 2,
        vertical: 1,
    });
    let (list_area, toy_area) = with_toy_column(content);
    if let Some(toy) = toy_area {
        toy_panel(f, toy, app, regions, toys);
    }

    panel(f, list_area);
    let title = match app.screen {
        Screen::Projects => " Select a project ",
        Screen::Education => " Select a course ",
        _ => " Select a role ",
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(TEAL))
        .title(title);
    let inner = block.inner(list_area);
    // Reserve two columns for the selection marker and one for the right edge.
    let width = inner.width.saturating_sub(3).max(1);
    let mut heights = Vec::new();
    let items: Vec<ListItem> = entries
        .iter()
        .map(|e| {
            let heading = Style::default().fg(accent_color(e.accent)).bold();
            let mut lines: Vec<Line> = wrap_text(e.org, width)
                .into_iter()
                .map(|name| Line::styled(name, heading))
                .collect();
            let mut info = wrap_text(e.title, width);
            let last = info.last_mut().expect("wrap_text always returns a line");
            let space = usize::from(width).saturating_sub(last.width() + e.date.width());
            if space >= 2 {
                last.push_str(&" ".repeat(space));
                last.push_str(e.date);
            } else {
                info.extend(wrap_text(e.date, width));
            }
            lines.extend(
                info.into_iter()
                    .map(|line| Line::styled(line, Style::default().fg(SECONDARY))),
            );
            if inner.height as usize >= entries.len() * 3 {
                lines.push(Line::default());
            }
            heights.push(lines.len() as u16);
            ListItem::new(lines)
        })
        .collect();

    let mut state = ListState::default();
    state.select(Some(
        app.selected_entry.min(entries.len().saturating_sub(1)),
    ));
    let list = List::new(items)
        .block(block)
        .highlight_style(Style::default().fg(NORD0).bg(FROST))
        .highlight_symbol("▶ ");
    f.render_stateful_widget(list, list_area, &mut state);
    register_rows(
        regions,
        inner,
        state.offset(),
        &heights,
        ClickAction::OpenEntry,
    );

    let hint = if app.screen == Screen::Projects {
        "↑↓ Select • Enter/→ Open • D Take the helm • Esc Back"
    } else {
        "↑↓ Select • Enter/→ Open • Esc Back"
    };
    footer(f, footer_area, hint, &NAV_BUTTONS, regions);
}

/// Level 2: the selected role's highlights, each shown in full (bold lead plus
/// the wrapped detail) as a selectable, scrollable list.
fn render_detail(f: &mut Frame<'_>, app: &App, regions: &Regions, toys: &mut toys::Toys) {
    let Some(entry) = app.current_entry() else {
        return;
    };
    let accent = accent_color(entry.accent);
    let [title_area, body_area, footer_area] = content_layout(f.area());
    title_bar(f, title_area, &format!("{} · {}", entry.org, entry.title));

    let content = body_area.inner(Margin {
        horizontal: 2,
        vertical: 1,
    });
    let (list_area, toy_area) = with_toy_column(content);
    if let Some(toy) = toy_area {
        toy_panel(f, toy, app, regions, toys);
    }
    panel(f, list_area);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(TEAL))
        .title(" Highlights ")
        .title_style(Style::default().fg(TEAL));
    let inner = block.inner(list_area);

    // Each item is multi-line, so reserve the highlight-symbol width and wrap.
    const SYMBOL_W: u16 = 2; // "▌ "
    let text_w = inner.width.saturating_sub(SYMBOL_W + 1).max(1);

    let mut heights: Vec<u16> = Vec::with_capacity(entry.bullets.len());
    let items: Vec<ListItem> = entry
        .bullets
        .iter()
        .map(|b| {
            let mut lines: Vec<Line> = Vec::new();
            if !b.lead.is_empty() {
                for line in wrap_text(b.lead, text_w) {
                    lines.push(Line::styled(line, Style::default().fg(accent).bold()));
                }
            }
            for wl in wrap_text(b.rest, text_w) {
                lines.push(Line::from(wl).style(Style::default().fg(NORD6)));
            }
            lines.push(Line::from("")); // spacer between highlights
            heights.push(lines.len() as u16);
            ListItem::new(lines)
        })
        .collect();

    let mut state = ListState::default();
    state.select(Some(
        app.selected_bullet
            .min(entry.bullets.len().saturating_sub(1)),
    ));
    let list = List::new(items)
        .block(block)
        .highlight_style(Style::default().bg(BUTTON))
        .highlight_symbol("▌ ");
    f.render_stateful_widget(list, list_area, &mut state);

    register_rows(
        regions,
        inner,
        state.offset(),
        &heights,
        ClickAction::OpenBullet,
    );

    let hint = if app.screen == Screen::Projects {
        "↑↓ Select • Enter/→ Read full • D Take the helm • ← Back"
    } else {
        "↑↓ Select • Enter/→ Read full • ← Back"
    };
    footer(f, footer_area, hint, &NAV_BUTTONS, regions);
}

/// Full-screen sailboat demo: the visitor steers, or hands back to the autopilot.
fn render_helm(f: &mut Frame<'_>, app: &App, regions: &Regions, sim: &sail::Sim) {
    let [title_area, body_area, footer_area] = content_layout(f.area());
    let name = app.current_entry().map_or("Sailboat", |e| e.org);
    title_bar(f, title_area, &format!("⛵ {name} · at the helm"));
    let chart = body_area.inner(Margin {
        horizontal: 2,
        vertical: 1,
    });
    panel(f, chart);
    sail::render(f, chart, sim, " Nav chart ", false);
    footer(
        f,
        footer_area,
        "←/→ Steer (Shift: fine) • Space Autopilot • Esc Back",
        &[
            ("◀ Port", ClickAction::Steer(-1)),
            ("Autopilot", ClickAction::Autopilot),
            ("Starboard ▶", ClickAction::Steer(1)),
            ("‹ Back", ClickAction::Back),
        ],
        regions,
    );
}

/// A centred reading column within `area`, capped at `max_width` so the text
/// stays comfortable on wide screens, then inset by the given margins.
fn centered_column(area: Rect, max_width: u16, horizontal: u16, vertical: u16) -> Rect {
    let w = area.width.min(max_width);
    let x = area.x + (area.width - w) / 2;
    Rect::new(x, area.y, w, area.height).inner(Margin {
        horizontal,
        vertical,
    })
}

/// Split text into sentences (on `". "`) so the focus view can space them out.
fn split_sentences(text: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    let mut cur = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        cur.push(c);
        if c == '.' && chars.peek() == Some(&' ') {
            chars.next(); // swallow the separating space
            sentences.push(cur.trim().to_string());
            cur.clear();
        }
    }
    if !cur.trim().is_empty() {
        sentences.push(cur.trim().to_string());
    }
    if sentences.is_empty() {
        sentences.push(text.to_string());
    }
    sentences
}

/// Level 3: read one highlight in full — a spacious, scrollable reading view.
fn render_focus(f: &mut Frame<'_>, app: &App, regions: &Regions, scroll_max: &Cell<u16>) {
    let Some(entry) = app.current_entry() else {
        return;
    };
    let Some(bullet) = entry.bullets.get(app.selected_bullet) else {
        return;
    };
    let accent = accent_color(entry.accent);

    let layout = content_layout(f.area());
    title_bar(f, layout[0], &format!("{} · {}", entry.org, entry.date));

    // Expanded body: a wide centred column with the lead as a heading and the
    // detail broken into spaced-out sentences.
    let mut lines: Vec<Line> = vec![Line::from("")];
    if !bullet.lead.is_empty() {
        lines.push(
            Line::from(bullet.lead)
                .style(Style::default().fg(accent).add_modifier(Modifier::BOLD))
                .centered(),
        );
        lines.push(Line::from(""));
    }
    for sentence in split_sentences(bullet.rest) {
        lines.push(Line::from(sentence).style(Style::default().fg(NORD6)));
        lines.push(Line::from(""));
    }

    render_scrollable(
        f,
        centered_column(layout[1], 76, 2, 1),
        lines,
        app.scroll,
        scroll_max,
    );

    footer(
        f,
        layout[2],
        "↑↓ Scroll • ← / Esc Back to highlights",
        &NAV_BUTTONS,
        regions,
    );
}

fn render_about(
    f: &mut Frame<'_>,
    app: &App,
    regions: &Regions,
    scroll_max: &Cell<u16>,
    toys: &mut toys::Toys,
) {
    let [title_area, body_area, footer_area] = content_layout(f.area());
    title_bar(f, title_area, app.screen.heading());

    let (text_area, toy_area) = with_toy_column(body_area.inner(Margin {
        horizontal: 2,
        vertical: 1,
    }));
    if let Some(toy) = toy_area {
        toy_panel(f, toy, app, regions, toys);
    }
    // about.md is hard-wrapped; rejoin each paragraph so it reflows to the
    // screen width (otherwise narrow screens get ragged double-wrapped lines).
    let mut lines: Vec<Line> = Vec::new();
    let mut paragraph = String::new();
    for raw in gc::ABOUT {
        let text = raw.trim();
        if text.is_empty() || text.starts_with('•') {
            if !paragraph.is_empty() {
                lines.push(Line::from(std::mem::take(&mut paragraph)));
            }
            lines.push(Line::from(text));
        } else {
            if !paragraph.is_empty() {
                paragraph.push(' ');
            }
            paragraph.push_str(text);
        }
    }
    if !paragraph.is_empty() {
        lines.push(Line::from(paragraph));
    }
    render_scrollable(f, text_area, lines, app.scroll, scroll_max);

    footer(
        f,
        footer_area,
        "↑↓ Scroll • Esc Back",
        &NAV_BUTTONS,
        regions,
    );
}

fn render_skills(
    f: &mut Frame<'_>,
    app: &App,
    regions: &Regions,
    scroll_max: &Cell<u16>,
    toys: &mut toys::Toys,
) {
    let [title_area, body_area, footer_area] = content_layout(f.area());
    title_bar(f, title_area, app.screen.heading());

    let palette = ["yellow", "green", "purple", "blue", "teal", "red", "orange"];
    let mut lines: Vec<Line> = Vec::new();
    let categories = match app.screen {
        Screen::Leadership => gc::LEADERSHIP,
        _ => gc::SKILLS,
    };
    for (i, cat) in categories.iter().enumerate() {
        let accent = accent_color(palette[i % palette.len()]);
        lines.push(
            Line::from(cat.name).style(Style::default().fg(accent).add_modifier(Modifier::BOLD)),
        );
        lines.push(Line::from(cat.items).style(Style::default().fg(NORD6)));
        lines.push(Line::from(""));
    }

    let (text_area, toy_area) = if app.screen == Screen::Leadership {
        (centered_column(body_area, 80, 2, 1), None)
    } else {
        with_toy_column(body_area.inner(Margin {
            horizontal: 2,
            vertical: 1,
        }))
    };
    if let Some(toy) = toy_area {
        toy_panel(f, toy, app, regions, toys);
    }
    render_scrollable(f, text_area, lines, app.scroll, scroll_max);

    footer(
        f,
        footer_area,
        "↑↓ Scroll • Esc Back",
        &NAV_BUTTONS,
        regions,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratzilla::ratatui::backend::TestBackend;

    #[test]
    fn experience_preserves_employer_and_dates() {
        for (width, height) in [(118, 40), (46, 44), (36, 24)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            let mut app = App::new();
            app.goto_section(Screen::Experience);
            let regions = Regions::default();
            let mut toys = toys::Toys::new();
            terminal
                .draw(|f| render_list(f, &app, &regions, &mut toys))
                .unwrap();
            let buffer = terminal.backend().buffer();
            let rows: Vec<String> = buffer
                .content
                .chunks(width as usize)
                .map(|row| row.iter().map(|cell| cell.symbol()).collect())
                .collect();
            let regions = regions.borrow();
            let (rect, _) = regions
                .iter()
                .find(|(_, action)| matches!(action, ClickAction::OpenEntry(0)))
                .unwrap();
            let lines = &rows[rect.y as usize..rect.bottom() as usize];
            assert!(lines[0].contains("RazorSecure"));
            assert!(
                lines
                    .iter()
                    .any(|line| line.contains("December 2019 – Present"))
            );
        }
    }

    #[test]
    fn scrolled_project_rows_open_the_visible_entry() {
        let mut terminal = Terminal::new(TestBackend::new(40, 18)).unwrap();
        let mut app = App::new();
        app.goto_section(Screen::Projects);
        let last = app.entries_len() - 1;
        app.selected_entry = last;
        let regions = Regions::default();
        let mut toys = toys::Toys::new();
        terminal
            .draw(|f| render_list(f, &app, &regions, &mut toys))
            .unwrap();
        let regions = regions.borrow();
        assert!(
            !regions
                .iter()
                .any(|(_, a)| matches!(a, ClickAction::OpenEntry(0)))
        );
        let (rect, action) = regions
            .iter()
            .find(|(_, a)| matches!(a, ClickAction::OpenEntry(i) if *i == last))
            .unwrap();
        assert!(rect.height >= 2);
        assert!(rect.bottom() <= 16);
        app.activate(*action);
        assert!(app.level == Level::Detail && app.selected_entry == last);
    }

    #[test]
    fn leadership_is_a_scrollable_section_with_a_direct_route() {
        let mut app = App::new();
        app.apply_route("#leadership");
        assert_eq!(app.screen, Screen::Leadership);
        assert_eq!(app.selected_menu, 5);
        assert_eq!(app.route(), "leadership");
        assert!(app.is_scroll_view());

        let mut terminal = Terminal::new(TestBackend::new(80, 20)).unwrap();
        let mut toys = toys::Toys::new();
        let scroll_max = Cell::new(0);
        terminal
            .draw(|f| ui(f, &app, &Regions::default(), &scroll_max, &mut toys, 0.0))
            .unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("Technical Leadership"));
        assert!(text.contains(gc::LEADERSHIP[0].name));
        assert!(scroll_max.get() > 0);
        app.step(true, scroll_max.get());
        assert_eq!(app.scroll, 1);
        app.back();
        assert_eq!(app.screen, Screen::Welcome);
    }

    #[test]
    fn short_narrow_welcome_preserves_the_role_and_all_six_actions() {
        let mut terminal = Terminal::new(TestBackend::new(36, 24)).unwrap();
        let mut app = App::new();
        let regions = Regions::default();
        let mut toys = toys::Toys::new();
        terminal
            .draw(|f| render_welcome(f, &app, &regions, &mut toys))
            .unwrap();
        let text: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect();
        for word in PROFILE.position.split_whitespace().filter(|w| *w != "·") {
            assert!(text.contains(word), "missing role word: {word}");
        }
        let regions = regions.borrow();
        for (i, screen) in Screen::all().iter().enumerate() {
            assert!(text.contains(&format!("{}. {}", i + 1, screen.title())));
            let (_, action) = regions
                .iter()
                .find(|(_, a)| matches!(a, ClickAction::Goto(s) if s == screen))
                .unwrap();
            app.activate(*action);
            assert_eq!(app.screen, *screen);
        }
    }

    #[test]
    fn welcome_chart_fits_available_space_and_opens_the_sailboat() {
        for (width, height, show_chart) in [(118, 40, true), (46, 44, true), (46, 24, false)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            let mut app = App::new();
            let regions = Regions::default();
            let mut toys = toys::Toys::new();
            terminal
                .draw(|f| render_welcome(f, &app, &regions, &mut toys))
                .unwrap();
            let regions = regions.borrow();
            for path in [CV_PDF, DARK_CV_PDF] {
                assert!(regions.iter().any(|(rect, action)| {
                    rect.right() <= width
                        && matches!(action, ClickAction::DownloadCv(url) if *url == path)
                }));
            }
            assert!(
                regions
                    .iter()
                    .any(|(_, action)| matches!(action, ClickAction::PlainView))
            );
            let chart = regions
                .iter()
                .find(|(_, a)| matches!(a, ClickAction::OpenDemo));
            assert_eq!(chart.is_some(), show_chart);
            if let Some((rect, action)) = chart {
                assert!(rect.bottom() <= height - 3);
                assert!(rect.width <= 76);
                app.activate(*action);
                assert!(app.helm && app.has_demo());
                assert!(app.route().ends_with("/helm"));
            }
        }
    }
}
