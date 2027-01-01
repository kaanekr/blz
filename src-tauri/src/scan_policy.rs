use crate::ocr_windows::Image;

// These are delays after a completed read. One worker owns all OCR operations.
pub const PROBE_MS: u64 = 550;
const HEARTBEAT: u64 = 1650;

#[derive(Default)]
pub struct Schedule {
    last: Option<u64>,
    retries: u8,
    errors: u8,
    held: u8,
    partial: bool,
    candidate: bool,
}

impl Schedule {
    pub fn delay(&self, open: bool) -> u64 {
        if self.errors > 0 {
            return [320, 650, 1300, 2600, 5000][usize::from(self.errors-1).min(4)];
        }
        if self.partial && self.retries <= 3 { return 320; }
        if open { 900 } else { PROBE_MS }
    }
    pub fn due(&self, now: u64, open: bool) -> bool {
        open || self.errors>0 || self.partial && self.retries<=3 ||
            self.last.is_none_or(|t| now.saturating_sub(t)>=HEARTBEAT)
    }
    pub fn probe(&mut self, visible:bool)->bool {
        let rising=visible && !self.candidate;
        self.candidate=visible;
        rising
    }
    pub fn failed(&mut self) -> bool {
        self.errors=self.errors.saturating_add(1);
        self.errors==3
    }
    // A title-like row with unreadable text is weak evidence. Never let a false
    // visual match keep old badges forever, or turn an OCR exception into a pick.
    pub fn observed(&mut self, now:u64, open:bool, visible:bool, empty:bool, partial:bool)->bool {
        self.last=Some(now);
        self.errors=0;
        self.candidate=visible;
        self.partial=partial || empty && (visible || open);
        self.retries=if self.partial {self.retries.saturating_add(1)} else {0};
        self.held=if open && empty && visible {self.held.saturating_add(1)} else {0};
        self.held>0 && self.held<=3
    }
}

// Sample three-pixel strides over the title band. Look for high contrast text
// in at least two separate columns on a dark row. This can only accelerate OCR.
pub fn title_row(img:&Image)->bool {
    let w=img.w as usize;
    let h=img.h as usize;
    if w<80 || h<8 {return false}
    let mut rows=0;
    for y in (0..h).step_by(3) {
        let mut edges=[0u16;5];
        let mut dark=0;
        let mut prev=false;
        for x in (0..w).step_by(3) {
            let i=4*(y*w+x);
            let v=img.bgra[i] as u16+img.bgra[i+1] as u16+img.bgra[i+2] as u16;
            if v<270 {dark+=1}
            if v>525 && !prev {edges[x*5/w]+=1}
            prev=v>525;
        }
        if dark*5>w && edges.iter().filter(|n|**n>=3).count()>=2 {
            rows+=1;
            if rows>=2 {return true}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn idle_has_a_heartbeat_even_if_probe_never_matches(){
        let mut s=Schedule::default();
        let mut scans=0;
        for i in 0..600 {
            let now=i*PROBE_MS;
            if s.due(now,false)||s.probe(false){
                scans+=1;
                s.observed(now,false,false,true,false);
            }
        }
        assert_eq!(scans,200);
        assert!(s.probe(true));
        assert!(!s.probe(true));
    }
    #[test]
    fn short_burst_then_backoff_and_recovery(){
        let mut s=Schedule::default();
        for i in 0..3 {
            assert!(s.observed(i,true,true,true,false));
            assert_eq!(s.delay(true),320);
        }
        assert!(!s.observed(4,true,true,true,false));
        assert_eq!(s.delay(true),900);
        for i in 1..=12 {assert_eq!(s.failed(),i==3)}
        assert_eq!(s.delay(true),5000);
        assert!(!s.observed(5,true,false,false,true));
        s.observed(6,true,true,false,false);
        assert_eq!(s.delay(true),900);
        assert!(!s.observed(7,true,false,true,false));
        assert_eq!(s.delay(true),320);
    }
    #[test]
    fn uniform_frames_have_no_titles(){
        for b in [0,50,200,255] {
            assert!(!title_row(&Image{bgra:vec![b;400*120*4],w:400,h:120}));
        }
    }
}
