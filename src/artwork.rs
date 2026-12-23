pub const ROBOT_LOGO_SVG: &str = r##"<svg viewBox="0 0 44 44" width="32" height="32" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
  <defs>
    <linearGradient id="domeGrad" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#c6f5ff"/>
      <stop offset="55%" stop-color="#35b7ff"/>
      <stop offset="100%" stop-color="#0d6ec2"/>
    </linearGradient>
    <linearGradient id="collarGrad" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#44d65c"/>
      <stop offset="100%" stop-color="#137527"/>
    </linearGradient>
  </defs>
  <ellipse cx="22" cy="7" rx="5" ry="4" fill="#2cc449" stroke="#112018" stroke-width="2.5"/>
  <path d="M10 26 C10 13, 14 7, 22 7 C30 7, 34 13, 34 26 Z" fill="url(#domeGrad)" stroke="#112018" stroke-width="2.5"/>
  <ellipse cx="22" cy="19" rx="7" ry="5.5" fill="#0d4a7c" opacity="0.65"/>
  <rect x="17" y="17.5" width="3.5" height="2" rx="1" fill="#ffffff"/>
  <rect x="23.5" y="17.5" width="3.5" height="2" rx="1" fill="#ffffff"/>
  <path d="M14 14 C15 11, 18 10, 20 10" stroke="#ffffff" stroke-width="2.3" stroke-linecap="round" fill="none" opacity="0.9"/>
  <ellipse cx="22" cy="28" rx="15" ry="6.5" fill="url(#collarGrad)" stroke="#112018" stroke-width="2.5"/>
  <path d="M9 28 L10 35 C10 38, 34 38, 34 35 L35 28" fill="url(#collarGrad)" stroke="#112018" stroke-width="2.5"/>
  <circle cx="17" cy="33" r="2" fill="#ffffff" stroke="#112018" stroke-width="1.2"/>
  <circle cx="27" cy="33" r="2" fill="#ff3b2f" stroke="#112018" stroke-width="1.2"/>
</svg>"##;

pub fn speaker_icon_svg(on: bool) -> &'static str {
    if on {
        r##"<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" fill="currentColor"/><path d="M15.5 8.5a5 5 0 0 1 0 7"/><path d="M19 5a10 10 0 0 1 0 14"/></svg>"##
    } else {
        r##"<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" fill="currentColor"/><line x1="23" y1="9" x2="17" y2="15"/><line x1="17" y1="9" x2="23" y2="15"/></svg>"##
    }
}
