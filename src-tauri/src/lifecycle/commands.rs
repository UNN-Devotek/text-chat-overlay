use super::*;

impl Lifecycle {
    pub(super) fn set_phase(&mut self, setup: bool, out: &mut Vec<Effect>) {
        self.phase = if setup {
            self.user_hidden = false;
            Phase::Setup
        } else {
            Phase::Ready
        };
        out.push(Effect::Window(Window::Panel(if setup {
            Panel::Setup
        } else {
            Panel::None
        })));
    }
    fn show(&mut self, show: Show, out: &mut Vec<Effect>) {
        self.intent = if show == Show::Passive {
            Intent::Inactive
        } else {
            Intent::Active
        };
        out.push(Effect::Window(Window::Show(show)))
    }
    pub(super) fn recover(&mut self, show: Show, out: &mut Vec<Effect>) {
        self.user_hidden = false;
        self.show(show, out)
    }
    fn hide(&mut self, explicit: bool, out: &mut Vec<Effect>) {
        self.user_hidden |= explicit;
        self.intent = Intent::Hidden;
        out.push(Effect::Window(Window::Hide { explicit }))
    }
    pub(super) fn automatic(&mut self, out: &mut Vec<Effect>) {
        if self.user_hidden || !self.eligible() {
            if self.status.visible || self.intent != Intent::Hidden {
                self.hide(false, out)
            }
        } else if self.intent == Intent::Hidden || !self.status.visible || self.status.minimized {
            self.show(Show::Passive, out)
        }
    }
    pub(super) fn command(&mut self, now: Duration, event: Event, out: &mut Vec<Effect>) {
        match event {
            Event::Hide => self.hide(true, out),
            Event::Toggle if self.status.visible && !self.status.minimized => self.hide(true, out),
            Event::Toggle => self.recover(
                if self.running {
                    Show::Passive
                } else {
                    Show::Active
                },
                out,
            ),
            Event::Focus => self.recover(Show::Composer, out),
            Event::SecondLaunch => self.recover(Show::Active, out),
            Event::TrayShow if self.eligible() => self.recover(Show::Active, out),
            Event::TrayShow if self.notify.is_none_or(|at| at <= now) => {
                self.notify = Some(now + Duration::from_secs(8));
                out.push(Effect::GameRequired)
            }
            Event::Mention if self.eligible() => self.recover(Show::Passive, out),
            Event::Panel(Panel::None) if self.phase == Phase::Setup => self.hide(true, out),
            Event::Activity => out.push(Effect::Window(Window::Wake)),
            Event::Panel(panel) if self.phase == Phase::Ready && panel != Panel::Setup => {
                out.push(Effect::Window(Window::Panel(panel)));
                if panel != Panel::None {
                    self.show(Show::Interactive, out)
                }
            }
            Event::Shortcut(key) => match key {
                BindingTarget::Preset(slot @ 1..=8) => out.push(Effect::Recall(slot)),
                BindingTarget::Preset(_) => {}
                BindingTarget::Action(action) => match action {
                    Action::Focus => self.command(now, Event::Focus, out),
                    Action::Toggle => self.command(now, Event::Toggle, out),
                    Action::Settings => self.command(now, Event::Panel(Panel::Settings), out),
                    Action::ClickThrough => out.push(Effect::Window(Window::ToggleManual)),
                    _ if self.phase == Phase::Ready => {
                        self.show(
                            if matches!(action, Action::ClanChat | Action::GoGlobal) {
                                Show::Passive
                            } else {
                                Show::Active
                            },
                            out,
                        );
                        out.push(Effect::Navigate(action))
                    }
                    _ => {}
                },
            },
            _ => {}
        }
    }
}
