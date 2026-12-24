pub const ROBOT_LOGO_SVG: &str = r##"<svg viewBox="5 1 34 39" width="22" height="22" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
  <defs>
    <linearGradient id="domeGrad" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#dcf9ff"/>
      <stop offset="52%" stop-color="#48c4ff"/>
      <stop offset="100%" stop-color="#0f78d4"/>
    </linearGradient>
    <linearGradient id="collarGrad" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#52e36a"/>
      <stop offset="100%" stop-color="#17852d"/>
    </linearGradient>
  </defs>
  <ellipse cx="22" cy="6.5" rx="5.2" ry="4" fill="#35d154" stroke="#0d1c14" stroke-width="2.4"/>
  <path d="M9.5 25.5 C9.5 12.5, 13.8 6.5, 22 6.5 C30.2 6.5, 34.5 12.5, 34.5 25.5 Z" fill="url(#domeGrad)" stroke="#0d1c14" stroke-width="2.4"/>
  <ellipse cx="22" cy="18.8" rx="7.2" ry="5.5" fill="#0b467a" opacity="0.72"/>
  <rect x="16.8" y="17.2" width="3.8" height="2.4" rx="1" fill="#ffffff"/>
  <rect x="23.4" y="17.2" width="3.8" height="2.4" rx="1" fill="#ffffff"/>
  <path d="M13.5 13.5 C14.8 10.6, 17.8 9.6, 20 9.6" stroke="#ffffff" stroke-width="2.4" stroke-linecap="round" fill="none" opacity="0.95"/>
  <ellipse cx="22" cy="27.5" rx="15" ry="6.5" fill="url(#collarGrad)" stroke="#0d1c14" stroke-width="2.4"/>
  <path d="M9 27.5 L10 34.8 C10 37.8, 34 37.8, 34 34.8 L35 27.5" fill="url(#collarGrad)" stroke="#0d1c14" stroke-width="2.4"/>
  <circle cx="17" cy="32.8" r="2.1" fill="#ffffff" stroke="#0d1c14" stroke-width="1.2"/>
  <circle cx="27" cy="32.8" r="2.1" fill="#ff3b2f" stroke="#0d1c14" stroke-width="1.2"/>
</svg>"##;

pub fn speaker_icon_svg(on: bool) -> &'static str {
    if on {
        r##"<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" fill="currentColor"/><path d="M15.5 8.5a5 5 0 0 1 0 7"/><path d="M19 5a10 10 0 0 1 0 14"/></svg>"##
    } else {
        r##"<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" fill="currentColor"/><line x1="23" y1="9" x2="17" y2="15"/><line x1="17" y1="9" x2="23" y2="15"/></svg>"##
    }
}

/// Classic 16x16 Java Applet steaming coffee cup window icon (matches 2002 XP Java Applet windows).
pub const JAVA_CUP_ICON_SVG: &str = r##"<svg viewBox="0 0 16 16" width="16" height="16" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
  <rect x="0.5" y="0.5" width="15" height="15" rx="2" fill="#f7f9fc" stroke="#2c538a" stroke-width="1"/>
  <path d="M6.8 2.2 C5.6 3.5, 8.2 4.3, 6.9 5.9" fill="none" stroke="#e03224" stroke-width="1.2" stroke-linecap="round"/>
  <path d="M9.6 2.6 C8.7 3.7, 10.6 4.4, 9.5 5.8" fill="none" stroke="#e03224" stroke-width="1.1" stroke-linecap="round"/>
  <path d="M4.2 7.2 H10.6 V10.1 C10.6 11.4, 9.2 12.1, 7.4 12.1 C5.6 12.1, 4.2 11.4, 4.2 10.1 Z" fill="#ffffff" stroke="#1e56a8" stroke-width="1.15"/>
  <path d="M10.6 7.8 H12.1 C12.9 7.8, 13.1 8.5, 13.1 9.1 C13.1 9.8, 12.6 10.4, 11.8 10.4 H10.6" fill="none" stroke="#1e56a8" stroke-width="1.1"/>
  <ellipse cx="7.7" cy="13.2" rx="4.9" ry="1.15" fill="none" stroke="#1e56a8" stroke-width="1.1"/>
</svg>"##;

/// Exact Windows XP Luna Minimize glyph (thick bar pinned bottom-left).
pub const XP_MIN_SVG: &str = r##"<svg viewBox="0 0 21 21" width="21" height="21" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
  <rect x="6" y="14" width="8" height="3" fill="#002375" opacity="0.65"/>
  <rect x="5" y="13" width="8" height="3" fill="#ffffff"/>
</svg>"##;

/// Exact Windows XP Luna Maximize glyph (window box with thick 3px header bar).
pub const XP_MAX_SVG: &str = r##"<svg viewBox="0 0 21 21" width="21" height="21" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
  <path d="M6 6 H16 V16 H6 Z M7.5 9 V14.5 H14.5 V9 Z" fill="#002375" opacity="0.65" fill-rule="evenodd"/>
  <path d="M5 5 H15 V15 H5 Z M6.5 8 V13.5 H13.5 V8 Z" fill="#ffffff" fill-rule="evenodd"/>
</svg>"##;

/// Exact Windows XP Luna Close glyph (crisp bold diagonal X).
pub const XP_CLOSE_SVG: &str = r##"<svg viewBox="0 0 21 21" width="21" height="21" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
  <path d="M6.8 6.8 L15.2 15.2 M15.2 6.8 L6.8 15.2" stroke="#6b0c04" stroke-width="2.5" stroke-linecap="square" opacity="0.65"/>
  <path d="M6 6 L14.4 14.4 M14.4 6 L6 14.4" stroke="#ffffff" stroke-width="2.4" stroke-linecap="square"/>
</svg>"##;

/// Classic 4-pane wavy Windows XP Start flag icon.
pub const XP_START_FLAG_SVG: &str = r##"<svg viewBox="0 0 18 18" width="16" height="16" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
  <g transform="translate(0.5 0.5)" opacity="0.4" fill="#000000">
    <path d="M2 4.3 C4.2 3.1, 6.5 3.3, 8.3 4.3 L7.4 8.6 C5.6 7.7, 3.6 7.6, 1.3 8.7 Z"/>
    <path d="M9.6 4.7 C11.5 5.6, 13.7 5.7, 15.9 4.5 L15.1 8.8 C13 9.9, 10.9 9.8, 8.8 8.9 Z"/>
    <path d="M1.2 9.8 C3.4 8.7, 5.5 8.8, 7.2 9.8 L6.4 14.1 C4.6 13.2, 2.6 13.1, 0.4 14.2 Z"/>
    <path d="M8.6 10.2 C10.6 11.1, 12.7 11.2, 14.9 10.1 L14.1 14.3 C12 15.5, 9.9 15.3, 7.8 14.4 Z"/>
  </g>
  <path d="M2 3.8 C4.2 2.6, 6.5 2.8, 8.3 3.8 L7.4 8.1 C5.6 7.2, 3.6 7.1, 1.3 8.2 Z" fill="#f34f1c"/>
  <path d="M9.6 4.2 C11.5 5.1, 13.7 5.2, 15.9 4 L15.1 8.3 C13 9.4, 10.9 9.3, 8.8 8.4 Z" fill="#7fbc00"/>
  <path d="M1.2 9.3 C3.4 8.2, 5.5 8.3, 7.2 9.3 L6.4 13.6 C4.6 12.7, 2.6 12.6, 0.4 13.7 Z" fill="#01a6f0"/>
  <path d="M8.6 9.7 C10.6 10.6, 12.7 10.7, 14.9 9.6 L14.1 13.8 C12 15, 9.9 14.8, 7.8 13.9 Z" fill="#ffba01"/>
</svg>"##;

/// Iconic Windows XP Luna 3-row diagonal dotted resize gripper in the bottom-right corner.
pub const XP_RESIZE_GRIP_SVG: &str = r##"<svg viewBox="0 0 12 12" width="12" height="12" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
  <g fill="#ffffff">
    <rect x="9" y="3" width="2" height="2"/><rect x="6" y="6" width="2" height="2"/><rect x="9" y="6" width="2" height="2"/>
    <rect x="3" y="9" width="2" height="2"/><rect x="6" y="9" width="2" height="2"/><rect x="9" y="9" width="2" height="2"/>
  </g>
  <g fill="#9d9986">
    <rect x="8" y="2" width="2" height="2"/><rect x="5" y="5" width="2" height="2"/><rect x="8" y="5" width="2" height="2"/>
    <rect x="2" y="8" width="2" height="2"/><rect x="5" y="8" width="2" height="2"/><rect x="8" y="8" width="2" height="2"/>
  </g>
</svg>"##;
