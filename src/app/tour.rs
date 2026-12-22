//! The first-run guide: it opens the real pages, lights up one real control at a time and
//! moves on when that control is used. The rest of the window is dimmed and does not react;
//! the lit control works as always. The guide never prints, saves, signs in or replaces an
//! open label by itself. Esc or closing the app pauses it ("Continue the guide" in the status
//! bar), Skip ends it, and Profile › Account starts it again.
use super::theme;
use eframe::egui::{self, pos2, vec2, Align, Color32, CornerRadius, Id, Key, Modifiers, Order, Pos2, Rect, RichText, Sense, Stroke, Vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Size,
    Text,
    Content,
    Save,
    Printer,
    Print,
    /// The card that ends it.
    End,
    /// Chosen on the last card: where a spreadsheet goes in.
    Data,
}

const STEPS: [Step; 6] = [Step::Size, Step::Text, Step::Content, Step::Save, Step::Printer, Step::Print];

impl Step {
    /// The control to light up, as its page marks it (see `mark`).
    pub fn target(self) -> &'static str {
        match self {
            Step::Size => "tour-size",
            Step::Text => "tour-text",
            Step::Content => "tour-content",
            Step::Save => "tour-save",
            Step::Printer => "tour-printer",
            Step::Print => "tour-print",
            Step::End => "",
            Step::Data => "tour-data",
        }
    }

    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Step::Size => ("Pick a size", "Pick the size printed on your roll, or type your own under Custom size and choose Next."),
            Step::Text => ("Add text", "Add text to your label. Barcodes and QR codes work the same way."),
            Step::Content => ("Say something", "Type what it should say on the label."),
            Step::Save => ("Save it", "Save keeps it in Templates, ready to print again."),
            Step::Printer => ("Choose a printer", "Choose your printer, or add one. You can do this later."),
            Step::Print => ("Print it", "Check the preview and how many labels it prints. Then print when you are ready."),
            Step::End => ("You know the way now", "That was new, design, save and print. Have a spreadsheet? Every row can become its own label."),
            Step::Data => ("Use a spreadsheet", "Import an Excel or CSV file here and put its columns on the label. Every row becomes its own label."),
        }
    }
}

/// What the app looks like now, to notice that a step was done by hand.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Facts {
    pub start_open: bool,
    /// Labels the New window started so far.
    pub made: u32,
    /// An open label that is not a new, empty one: the size step would replace it.
    pub has_work: bool,
    pub objects: usize,
    /// Nothing on the label would print: no objects, or only texts without words.
    pub blank: bool,
    /// There is a text to type in.
    pub has_text: bool,
    pub content: String,
    /// A text box has the keyboard.
    pub typing: bool,
    pub saved: bool,
    pub printer: String,
    pub prints: u64,
    pub data: bool,
}

/// What the app has to do for the guide.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// Open the page this step is about.
    Enter(Step),
    /// Next on the size step: make a label of the size shown.
    Create,
    Skipped,
    Finished,
    Paused,
}

#[derive(Default)]
pub struct Tour {
    /// The steps that apply, and which one is shown. None: not running.
    at: Option<usize>,
    steps: Vec<Step>,
    /// Where it was paused, for the chip.
    paused: Option<Step>,
    before: Facts,
    /// Frames this step has waited for its control to appear.
    missing: u32,
    entered: bool,
    height: f32,
}

/// The control the guide is looking for, and where it was drawn.
#[derive(Clone, Default)]
struct Looking {
    name: &'static str,
    /// Bring it into view: only on the first frames, so scrolling stays free after that.
    reveal: bool,
    found: Option<Rect>,
}

fn slot() -> Id {
    Id::new("tour-looking")
}

/// A page calls this for each control the guide can light up. Costs one lookup when idle.
pub fn mark(ui: &egui::Ui, name: &'static str, rect: Rect) {
    let Some(mut looking) = ui.ctx().data(|d| d.get_temp::<Looking>(slot())).filter(|l| l.name == name) else { return };
    if looking.reveal {
        ui.scroll_to_rect_animation(rect.expand(12.), None, egui::style::ScrollAnimation::none());
    }
    let seen = rect.intersect(ui.clip_rect());
    if seen.is_positive() {
        // A control made of several parts lights up as one.
        looking.found = Some(looking.found.map_or(seen, |r| r.union(seen)));
        ui.ctx().data_mut(|d| d.insert_temp(slot(), looking));
    }
}

/// Whether Windows is set to show animations.
fn motion() -> bool {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn SystemParametersInfoW(action: u32, param: u32, out: *mut i32, flags: u32) -> i32;
        }
        const GET_CLIENT_AREA_ANIMATION: u32 = 0x1042;
        let mut on = 1i32;
        // Fails only on systems without the setting; they keep animations.
        unsafe { SystemParametersInfoW(GET_CLIENT_AREA_ANIMATION, 0, &mut on, 0) };
        on != 0
    }
    #[cfg(not(windows))]
    true
}

impl Tour {
    pub fn running(&self) -> bool {
        self.at.is_some()
    }

    pub fn step(&self) -> Option<Step> {
        self.at.map(|i| self.steps[i])
    }

    pub fn paused(&self) -> bool {
        self.paused.is_some() && self.at.is_none()
    }

    /// The step to remember for the next start of the app: 0 is none.
    pub fn saved(&self) -> u8 {
        self.step().or(self.paused).and_then(|s| STEPS.iter().position(|x| *x == s)).map_or(0, |i| i as u8 + 1)
    }

    /// Closed in the middle last time: wait behind the chip instead of starting over.
    pub fn restore(&mut self, saved: u8) {
        self.paused = STEPS.get(usize::from(saved).wrapping_sub(1)).copied();
    }

    /// From the first step that applies, or from where it was paused.
    pub fn begin(&mut self, facts: &Facts) {
        self.steps = STEPS.iter().copied().filter(|s| *s != Step::Size || !facts.has_work).collect();
        // The later steps are about a label of one's own: without one it begins at the size.
        // And with nothing on it, at adding something.
        let wanted = self.paused.take().filter(|_| facts.has_work).map(|s| if facts.blank { Step::Text } else { s });
        let from = wanted.and_then(|s| self.steps.iter().position(|x| *x == s)).unwrap_or(0);
        self.go(from, facts);
    }

    pub fn restart(&mut self, facts: &Facts) {
        self.paused = None;
        self.begin(facts);
    }

    fn go(&mut self, to: usize, facts: &Facts) {
        self.at = Some(to);
        self.before = facts.clone();
        self.missing = 0;
        self.entered = false;
    }

    pub fn pause(&mut self) {
        self.paused = self.step().filter(|s| STEPS.contains(s));
        self.at = None;
    }

    fn stop(&mut self) {
        self.at = None;
        self.paused = None;
    }

    /// The step's own action was done.
    fn done(&self, step: Step, now: &Facts) -> bool {
        let was = &self.before;
        match step {
            // Closing the window without a choice leaves the label that was there.
            Step::Size => now.made != was.made && !now.start_open,
            Step::Text => now.objects > was.objects,
            Step::Content => now.content != was.content && !now.content.trim().is_empty() && !now.typing,
            Step::Save => now.saved && !was.saved,
            Step::Printer => !now.printer.is_empty() && now.printer != was.printer,
            Step::Print => now.prints > was.prints,
            Step::Data => now.data && !was.data,
            Step::End => false,
        }
    }

    /// Esc pauses. Taken before the page's own shortcuts see the key.
    pub fn keys(&mut self, ctx: &egui::Context) -> Option<Event> {
        let free = self.running() && !ctx.memory(|m| m.any_popup_open());
        if free && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if matches!(self.step(), Some(Step::End | Step::Data)) {
                self.stop();
                return Some(Event::Finished);
            }
            self.pause();
            return Some(Event::Paused);
        }
        None
    }

    /// Draws the guide over the finished page. Call last, once a frame.
    pub fn show(&mut self, ctx: &egui::Context, facts: &Facts) -> Option<Event> {
        let at = self.at?;
        let step = self.steps[at];
        if !self.entered {
            self.entered = true;
            ctx.data_mut(|d| d.insert_temp(slot(), Looking { name: step.target(), reveal: true, found: None }));
            ctx.request_repaint();
            return Some(Event::Enter(step));
        }
        // Entering a page can change the facts by itself (opening New, selecting a text).
        if self.missing == 0 && self.before.start_open != facts.start_open && step == Step::Size && facts.start_open {
            self.before.start_open = true;
        }
        if self.done(step, facts) {
            return self.forward(facts);
        }
        if step == Step::Size && self.before.start_open && !facts.start_open {
            self.pause();
            return Some(Event::Paused);
        }
        // The text was deleted again: there is nothing to type in, save or print.
        if step == Step::Content && facts.objects == 0 {
            self.go(at.saturating_sub(1), facts);
            return None;
        }
        // Another dialog or window asks something: let it, and come back after.
        let looking = ctx.data(|d| d.get_temp::<Looking>(slot())).unwrap_or_default();
        let hole = looking.found;
        ctx.data_mut(|d| d.insert_temp(slot(), Looking { name: step.target(), reveal: self.missing < 3, found: None }));
        self.missing = self.missing.saturating_add(1);
        if step != Step::End && hole.is_none() {
            // The page may need a moment. A control that never shows up is left out.
            if self.missing > 40 {
                return self.forward(facts);
            }
            ctx.request_repaint();
            return None;
        }
        self.missing = self.missing.max(4);
        self.draw(ctx, at, step, hole, facts)
    }

    fn forward(&mut self, facts: &Facts) -> Option<Event> {
        let at = self.at?;
        if at + 1 < self.steps.len() {
            // Only a barcode or a picture was added: there is no text to change.
            let past = self.steps[at + 1] == Step::Content && !facts.has_text && at + 2 < self.steps.len();
            self.go(at + if past { 2 } else { 1 }, facts);
        } else if self.steps[at] == Step::Data || self.steps[at] == Step::End {
            self.stop();
            return Some(Event::Finished);
        } else {
            self.steps.push(Step::End);
            self.go(at + 1, facts);
        }
        None
    }

    fn draw(&mut self, ctx: &egui::Context, at: usize, step: Step, hole: Option<Rect>, facts: &Facts) -> Option<Event> {
        let pal = theme::palette(ctx);
        let screen = ctx.screen_rect();
        // Glides from control to control, unless the system asks for no animations.
        let hole = hole.map(|r| {
            let r = r.expand(6.).intersect(screen.shrink(2.));
            let glide = |name: &str, v: f32| if motion() { ctx.animate_value_with_time(Id::new(("tour-hole", name)), v, 0.18) } else { v };
            Rect::from_min_max(pos2(glide("l", r.left()), glide("t", r.top())), pos2(glide("r", r.right()), glide("b", r.bottom())))
        });
        // A list opened from the lit control must stay usable.
        let list_open = ctx.memory(|m| m.any_popup_open());
        let dim = Color32::from_black_alpha(if ctx.style().visuals.dark_mode { 150 } else { 110 });
        let around = match hole {
            Some(h) => vec![
                Rect::from_min_max(screen.min, pos2(screen.right(), h.top())),
                Rect::from_min_max(pos2(screen.left(), h.bottom()), screen.max),
                Rect::from_min_max(pos2(screen.left(), h.top()), pos2(h.left(), h.bottom())),
                Rect::from_min_max(pos2(h.right(), h.top()), pos2(screen.right(), h.bottom())),
            ],
            None => vec![screen],
        };
        if !list_open {
            for (n, part) in around.into_iter().enumerate().filter(|(_, r)| r.is_positive()) {
                egui::Area::new(Id::new(("tour-dim", n))).order(Order::Tooltip).fixed_pos(part.min).constrain(false).movable(false).show(ctx, |ui| {
                    let (rect, _) = ui.allocate_exact_size(part.size(), Sense::click_and_drag());
                    ui.painter().rect_filled(rect, 0., dim);
                });
            }
        }
        if let Some(h) = hole {
            let layer = egui::LayerId::new(Order::Tooltip, Id::new("tour-ring"));
            ctx.layer_painter(layer).rect_stroke(h, CornerRadius::same(10), Stroke::new(2.5_f32, pal.accent), egui::StrokeKind::Outside);
        }

        let width = 300_f32.min(screen.width() - 32.);
        let size = vec2(width + 32., if self.height > 0. { self.height } else { 176. });
        let (title, mut text) = step.words();
        if step == Step::Print && facts.printer.is_empty() {
            text = "With a printer added, this button prints your label. Check the preview first.";
        }
        // The words name the tools next to Text, so the card stays clear of all three.
        let beside = hole.map(|h| if step == Step::Text { Rect::from_min_size(h.min, vec2(h.width() * 3., h.height())) } else { h });
        let numbered = self.steps.iter().filter(|s| STEPS.contains(s)).count();
        let mut event = None;
        let mut to = None;
        let area = egui::Area::new(Id::new("tour-card")).order(Order::Tooltip).fixed_pos(place(screen, beside, size)).constrain_to(screen.shrink(8.)).movable(false);
        let shown = area.show(ctx, |ui| {
            egui::Frame::new().fill(pal.panel).stroke(Stroke::new(1.0_f32, pal.border)).corner_radius(14).inner_margin(16).shadow(ui.style().visuals.window_shadow).show(ui, |ui| {
                ui.set_width(width);
                if at < numbered {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{} of {numbered}", at + 1)).color(pal.muted).small());
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Later").on_hover_text("Go on from the status bar whenever you like (Esc)").clicked() {
                                event = Some(Event::Paused);
                            }
                        });
                    });
                }
                ui.label(RichText::new(title).strong().size(17.));
                ui.add_space(2.);
                ui.label(text);
                ui.add_space(12.);
                ui.horizontal(|ui| {
                    if at < numbered && ui.button("Skip the guide").on_hover_text("Start it again under Profile, Account").clicked() {
                        event = Some(Event::Skipped);
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let next = match step {
                            Step::End | Step::Data => "Finish",
                            _ => "Next",
                        };
                        // An empty label is not worth saving or printing: something goes on it first.
                        let empty = matches!(step, Step::Text | Step::Content) && facts.blank;
                        let r = ui.add_enabled_ui(!empty, |ui| theme::primary_button(ui, None, next)).inner;
                        // The keyboard starts on Next, except where the step is about typing.
                        if self.missing == 4 && step != Step::Content && !empty {
                            r.request_focus();
                        }
                        if r.clicked() {
                            to = Some(at + 1);
                        }
                        if step == Step::End && ui.button("Use a spreadsheet").clicked() {
                            event = Some(Event::Enter(Step::Data));
                        }
                        // A new size would replace the label: not once there is something on it.
                        if at > 0 && at < numbered && !(self.steps[at - 1] == Step::Size && facts.has_work) && ui.button("Back").clicked() {
                            to = Some(at - 1);
                        }
                    });
                });
            });
        });
        self.missing = self.missing.saturating_add(1);
        ctx.move_to_top(shown.response.layer_id);
        let height = shown.response.rect.height();
        if (height - self.height).abs() > 0.5 {
            self.height = height;
            ctx.request_repaint();
        }
        match (event, to) {
            (Some(Event::Skipped), _) => {
                self.stop();
                Some(Event::Skipped)
            }
            (Some(Event::Paused), _) => {
                self.pause();
                Some(Event::Paused)
            }
            (Some(Event::Enter(Step::Data)), _) => {
                self.steps.push(Step::Data);
                let last = self.steps.len() - 1;
                self.go(last, facts);
                None
            }
            (_, Some(i)) if i > at && step == Step::Size => Some(Event::Create),
            (_, Some(i)) if i > at => self.forward(facts),
            (_, Some(i)) => {
                self.go(i, facts);
                None
            }
            _ => None,
        }
    }
}

/// Beside the lit control where there is room: the side towards the middle of the window
/// first, then the other side, below and above. Never over the control if it can be helped.
fn place(screen: Rect, hole: Option<Rect>, size: Vec2) -> Pos2 {
    let Some(h) = hole else { return screen.center() - size / 2. };
    let room = screen.shrink(12.);
    let gap = 14.;
    // The bar along the top, with Undo and the name of the label, stays free.
    const BAR: f32 = 52.;
    let in_bar = h.bottom() <= screen.top() + BAR + 8.;
    let highest = room.top() + if in_bar { 0. } else { BAR };
    let y = (h.center().y - size.y / 2.).clamp(highest, (room.bottom() - size.y).max(highest));
    let x = (h.center().x - size.x / 2.).clamp(room.left(), (room.right() - size.x).max(room.left()));
    let left = pos2(h.left() - gap - size.x, y);
    let right = pos2(h.right() + gap, y);
    let sides = if h.center().x > screen.center().x { [left, right] } else { [right, left] };
    let fits = |p: &Pos2| room.contains_rect(Rect::from_min_size(*p, size));
    let below = pos2(x, h.bottom() + gap);
    let above = pos2(x, h.top() - gap - size.y);
    let order = if in_bar { [below, sides[0], sides[1], above] } else { [sides[0], sides[1], below, above] };
    order
        .into_iter()
        .find(fits)
        .unwrap_or(pos2(room.right() - size.x, room.bottom() - size.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_never_covers_the_control_when_there_is_room() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1200., 800.));
        let size = vec2(332., 180.);
        for hole in [
            Rect::from_min_size(pos2(10., 80.), vec2(210., 40.)),
            Rect::from_min_size(pos2(880., 200.), vec2(300., 90.)),
            Rect::from_min_size(pos2(200., 4.), vec2(30., 30.)),
            Rect::from_min_size(pos2(40., 60.), vec2(1100., 300.)),
        ] {
            let card = Rect::from_min_size(place(screen, Some(hole), size), size);
            assert!(screen.contains_rect(card), "{card:?} leaves the window");
            assert!(!card.intersects(hole), "{card:?} covers {hole:?}");
        }
    }

    #[test]
    fn an_open_label_is_never_replaced_and_pausing_comes_back_to_the_same_step() {
        let mut tour = Tour::default();
        tour.begin(&Facts { has_work: true, ..Default::default() });
        assert_eq!(tour.step(), Some(Step::Text), "with work open, the size step is left out");
        let work = Facts { has_work: true, ..Default::default() };
        tour.go(2, &work);
        assert_eq!(tour.step(), Some(Step::Save));
        tour.pause();
        assert!(tour.paused() && !tour.running());
        let mut later = Tour::default();
        later.restore(tour.saved());
        assert!(later.paused(), "after a restart it waits behind the chip");
        later.begin(&work);
        assert_eq!(later.step(), Some(Step::Save));
        // Emptied meanwhile: something goes on it first.
        let mut emptied = Tour::default();
        emptied.restore(tour.saved());
        emptied.begin(&Facts { has_work: true, blank: true, ..Default::default() });
        assert_eq!(emptied.step(), Some(Step::Text));
        // Without a label of one's own there is nothing to save: it begins at the size.
        let mut fresh = Tour::default();
        fresh.restore(tour.saved());
        fresh.begin(&Facts::default());
        assert_eq!(fresh.step(), Some(Step::Size));
    }

    #[test]
    fn the_card_leaves_the_top_bar_free() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1200., 800.));
        let size = vec2(332., 180.);
        for hole in [Rect::from_min_size(pos2(170., 4.), vec2(44., 40.)), Rect::from_min_size(pos2(6., 70.), vec2(70., 60.))] {
            let card = Rect::from_min_size(place(screen, Some(hole), size), size);
            assert!(card.top() >= 50., "{card:?} lies over the bar");
        }
    }

    #[test]
    fn a_step_is_done_by_doing_it() {
        let mut tour = Tour::default();
        tour.begin(&Facts { start_open: true, ..Default::default() });
        assert!(tour.done(Step::Size, &Facts { made: 1, ..Default::default() }));
        assert!(!tour.done(Step::Size, &Facts::default()), "the window was only closed");
        assert!(!tour.done(Step::Content, &Facts { content: "  ".into(), ..Default::default() }), "spaces say nothing");
        assert!(!tour.done(Step::Content, &Facts { content: "Bread".into(), typing: true, ..Default::default() }), "not at the first key");
        assert!(tour.done(Step::Content, &Facts { content: "Bread".into(), ..Default::default() }));
        assert!(!tour.done(Step::Print, &Facts { printer: "4B".into(), ..Default::default() }));
    }
}
