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

pub const PLAY_BANNER_SVG: &str = r##"<svg viewBox="0 0 560 220" width="100%" height="100%" preserveAspectRatio="xMidYMid slice" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
  <defs>
    <linearGradient id="playSand" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#f0d8af"/>
      <stop offset="100%" stop-color="#d4b17c"/>
    </linearGradient>
    <linearGradient id="playFade" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#ffffff" stop-opacity="1"/>
      <stop offset="22%" stop-color="#ffffff" stop-opacity="0"/>
    </linearGradient>
    <linearGradient id="beaconRed" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#ff6b57"/>
      <stop offset="55%" stop-color="#e31919"/>
      <stop offset="100%" stop-color="#910909"/>
    </linearGradient>
  </defs>
  <rect width="560" height="220" fill="url(#playSand)"/>
  <path d="M18 175 L155 128 L225 140 L375 88 L475 94 L560 55" fill="none" stroke="#189cff" stroke-width="26" stroke-linecap="round" stroke-linejoin="round"/>
  <path d="M18 175 L155 128 L225 140 L375 88 L475 94 L560 55" fill="none" stroke="#ffffff" stroke-width="11" stroke-linecap="round" stroke-linejoin="round"/>
  <polygon points="452,44 468,78 510,66 482,98 518,125 474,116 460,156 442,118 398,126 428,94 405,62 442,76" fill="#ffffff" stroke="#189cff" stroke-width="4.5" stroke-linejoin="round"/>
  <g transform="translate(88, -22) rotate(-10)">
    <rect x="0" y="0" width="96" height="72" rx="4" fill="#1895de" stroke="#0d2a42" stroke-width="4.5"/>
    <rect x="0" y="64" width="96" height="18" fill="#0b5c99" stroke="#0d2a42" stroke-width="4.5"/>
  </g>
  <g transform="translate(465, 130) rotate(-12)">
    <rect x="0" y="0" width="110" height="86" rx="5" fill="#1895de" stroke="#0d2a42" stroke-width="4.5"/>
    <path d="M16 18 L48 18" stroke="#c8f2ff" stroke-width="4.5" stroke-linecap="round"/>
  </g>
  <g transform="translate(205, 18) rotate(-11)">
    <ellipse cx="78" cy="182" rx="74" ry="18" fill="#9a7545" opacity="0.5"/>
    <g stroke="#fff8c4" stroke-width="5" stroke-linecap="round">
      <line x1="28" y1="22" x2="10" y2="8"/>
      <line x1="78" y1="4" x2="78" y2="-14"/>
      <line x1="128" y1="22" x2="146" y2="8"/>
    </g>
    <path d="M52 54 L52 34 C52 14, 104 14, 104 34 L104 54 Z" fill="url(#beaconRed)" stroke="#16212b" stroke-width="5"/>
    <path d="M62 32 C64 24, 72 20, 78 21" fill="none" stroke="#ffffff" stroke-width="4.5" stroke-linecap="round" opacity="0.85"/>
    <rect x="44" y="50" width="68" height="15" rx="3" fill="#3a4a58" stroke="#16212b" stroke-width="4.5"/>
    <rect x="14" y="62" width="128" height="108" rx="8" fill="#2c3a47" stroke="#16212b" stroke-width="5.5"/>
    <rect x="20" y="68" width="116" height="24" rx="4" fill="#516272"/>
    <g fill="#f5de16" stroke="#16212b" stroke-width="2.5">
      <polygon points="22,102 42,102 34,158 18,158"/>
      <polygon points="114,102 134,102 138,158 122,158"/>
    </g>
    <g stroke="#16212b" stroke-width="5">
      <line x1="20" y1="118" x2="40" y2="108"/>
      <line x1="18" y1="142" x2="38" y2="132"/>
      <line x1="116" y1="118" x2="136" y2="108"/>
      <line x1="118" y1="142" x2="138" y2="132"/>
    </g>
    <rect x="46" y="96" width="64" height="62" rx="4" fill="#18222b" stroke="#16212b" stroke-width="4"/>
    <polygon points="84,104 66,129 79,129 72,152 94,124 80,124" fill="#ffe61a"/>
    <circle cx="30" cy="80" r="4" fill="#9fb0bd" stroke="#16212b" stroke-width="2"/>
    <circle cx="126" cy="80" r="4" fill="#9fb0bd" stroke="#16212b" stroke-width="2"/>
    <circle cx="30" cy="158" r="4" fill="#9fb0bd" stroke="#16212b" stroke-width="2"/>
    <circle cx="126" cy="158" r="4" fill="#9fb0bd" stroke="#16212b" stroke-width="2"/>
  </g>
  <rect width="560" height="220" fill="url(#playFade)"/>
</svg>"##;

pub fn speaker_icon_svg(on: bool) -> &'static str {
    if on {
        r##"<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" fill="currentColor"/><path d="M15.5 8.5a5 5 0 0 1 0 7"/><path d="M19 5a10 10 0 0 1 0 14"/></svg>"##
    } else {
        r##"<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5" fill="currentColor"/><line x1="23" y1="9" x2="17" y2="15"/><line x1="17" y1="9" x2="23" y2="15"/></svg>"##
    }
}
