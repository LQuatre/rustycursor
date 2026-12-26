//! HyperGlass on the main window via `rf-glass`: keeps Acrylic while starting, turns the window
//! transparent once `Running`, and falls back to Acrylic if the engine fails.

/// Result of one poll of the glass engine.
#[derive(Debug, PartialEq, Eq)]
pub enum Poll {
    Stop,
    Starting,
    Running { first: bool },
    Failed,
}

#[derive(Default)]
pub struct Glass {
    hwnd: isize,
    generation: u32,
    shown: bool,
    dark: Option<bool>,
}

impl Glass {
    pub fn is_on(&self) -> bool {
        self.hwnd != 0
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    pub fn generation(&self) -> u32 {
        self.generation
    }

    /// Updates HyperGlass' global parameters (`frost`, `tint`, `refraction`, `saturation`).
    pub fn set_look(hg: [u8; 5]) {
        #[cfg(windows)]
        {
            rf_glass::set_look(rf_glass::LookParams {
                frost: f32::from(hg[0]),
                tint: f32::from(hg[1]),
                refraction: f32::from(hg[2]),
                saturation: f32::from(hg[3]),
            });
        }
        #[cfg(not(windows))]
        let _ = hg;
    }

    /// Attaches HyperGlass behind `hwnd`. Returns `false` if it could not start.
    pub fn start(&mut self, hwnd: isize, dark: bool) -> bool {
        self.stop();
        self.generation = self.generation.wrapping_add(1);
        #[cfg(windows)]
        {
            if hwnd == 0 {
                return false;
            }
            if !rf_glass::attach(hwnd, dark) {
                rf_glass::detach(hwnd);
                return false;
            }
            rf_glass::set_freezable(hwnd, true);
            self.hwnd = hwnd;
            self.dark = Some(dark);
            true
        }
        #[cfg(not(windows))]
        {
            let _ = (hwnd, dark);
            false
        }
    }

    pub fn poll(&mut self, generation: u32) -> Poll {
        if generation != self.generation || self.hwnd == 0 {
            return Poll::Stop;
        }
        #[cfg(windows)]
        {
            match rf_glass::state(self.hwnd) {
                rf_glass::GlassState::Failed(_) => {
                    self.stop();
                    Poll::Failed
                }
                rf_glass::GlassState::Off => Poll::Stop,
                rf_glass::GlassState::Starting => Poll::Starting,
                rf_glass::GlassState::Running => {
                    let first = !self.shown;
                    self.shown = true;
                    Poll::Running { first }
                }
            }
        }
        #[cfg(not(windows))]
        Poll::Stop
    }

    pub fn set_dark(&mut self, dark: bool) {
        if self.hwnd == 0 || self.dark == Some(dark) {
            return;
        }
        self.dark = Some(dark);
        #[cfg(windows)]
        rf_glass::set_dark(self.hwnd, dark);
    }

    pub fn stop(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        #[cfg(windows)]
        if self.hwnd != 0 {
            rf_glass::detach(self.hwnd);
        }
        self.hwnd = 0;
        self.dark = None;
        self.shown = false;
    }
}

impl Drop for Glass {
    fn drop(&mut self) {
        self.stop();
    }
}
