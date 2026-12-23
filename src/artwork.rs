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

pub fn wordmark_svg(class_name: &str) -> String {
    format!(
        r##"<svg class="{class_name}" viewBox="0 0 430 82" xmlns="http://www.w3.org/2000/svg" role="img" aria-label="TESLATRON">
  <defs>
    <linearGradient id="wmFill" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#ccfaff"/>
      <stop offset="28%" stop-color="#33c9ff"/>
      <stop offset="56%" stop-color="#02a8f4"/>
      <stop offset="85%" stop-color="#0c7fd1"/>
      <stop offset="100%" stop-color="#22c0ff"/>
    </linearGradient>
    <linearGradient id="wmGloss" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#ffffff" stop-opacity="0.88"/>
      <stop offset="100%" stop-color="#ffffff" stop-opacity="0"/>
    </linearGradient>
    <filter id="wmShadow" x="-4%" y="-8%" width="108%" height="122%">
      <feDropShadow dx="0" dy="3" stdDeviation="1.5" flood-color="#062238" flood-opacity="0.45"/>
    </filter>
  </defs>
  <g filter="url(#wmShadow)" transform="skewX(-5) translate(8, 0)">
    <text x="6" y="64"
      font-family="Impact, 'Arial Black', 'Trebuchet MS', sans-serif"
      font-size="68" font-weight="900" letter-spacing="-1.5"
      fill="url(#wmFill)" stroke="#092d4a" stroke-width="8"
      paint-order="stroke fill" stroke-linejoin="round">TESLATRON</text>
    <text x="6" y="64"
      font-family="Impact, 'Arial Black', 'Trebuchet MS', sans-serif"
      font-size="68" font-weight="900" letter-spacing="-1.5"
      fill="none" stroke="#7be7ff" stroke-width="2" opacity="0.7"
      stroke-linejoin="round">TESLATRON</text>
    <clipPath id="wmTopClip"><rect x="0" y="6" width="440" height="29"/></clipPath>
    <text x="6" y="64" clip-path="url(#wmTopClip)"
      font-family="Impact, 'Arial Black', 'Trebuchet MS', sans-serif"
      font-size="68" font-weight="900" letter-spacing="-1.5"
      fill="url(#wmGloss)">TESLATRON</text>
  </g>
</svg>"##
    )
}

pub const HERO_ARENA_SVG: &str = r##"<svg viewBox="0 0 560 320" width="100%" height="100%" preserveAspectRatio="xMidYMid slice" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
  <defs>
    <linearGradient id="sandBg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#ecd4aa"/>
      <stop offset="100%" stop-color="#d2af7b"/>
    </linearGradient>
    <linearGradient id="heroFade" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#ffffff" stop-opacity="1"/>
      <stop offset="20%" stop-color="#ffffff" stop-opacity="0"/>
    </linearGradient>
    <linearGradient id="blueTop" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#45c2ff"/>
      <stop offset="100%" stop-color="#0d7cc7"/>
    </linearGradient>
    <linearGradient id="grayTop" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#b9c0c2"/>
      <stop offset="100%" stop-color="#7c8487"/>
    </linearGradient>
    <linearGradient id="robotBody" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#3cd854"/>
      <stop offset="65%" stop-color="#15992d"/>
      <stop offset="100%" stop-color="#0c631c"/>
    </linearGradient>
    <linearGradient id="robotGlass" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#d8f9ff"/>
      <stop offset="45%" stop-color="#36b5f5"/>
      <stop offset="100%" stop-color="#116fc4"/>
    </linearGradient>
  </defs>
  <rect width="560" height="320" fill="url(#sandBg)"/>
  <g stroke="#c29d6a" stroke-width="2" opacity="0.35">
    <line x1="80" y1="0" x2="20" y2="320"/>
    <line x1="210" y1="0" x2="180" y2="320"/>
    <line x1="340" y1="0" x2="360" y2="320"/>
    <line x1="470" y1="0" x2="530" y2="320"/>
    <line x1="0" y1="85" x2="560" y2="75"/>
    <line x1="0" y1="185" x2="560" y2="175"/>
    <line x1="0" y1="285" x2="560" y2="275"/>
  </g>
  <g>
    <path d="M25 190 L130 165 L185 182 L310 135 L425 142 L560 95" fill="none" stroke="#189cff" stroke-width="28" stroke-linecap="round" stroke-linejoin="round"/>
    <path d="M25 190 L130 165 L185 182 L310 135 L425 142 L560 95" fill="none" stroke="#ffffff" stroke-width="12" stroke-linecap="round" stroke-linejoin="round"/>
    <path d="M350 0 L380 85 L435 140 L485 210 L560 255" fill="none" stroke="#189cff" stroke-width="22" stroke-linecap="round" stroke-linejoin="round"/>
    <path d="M350 0 L380 85 L435 140 L485 210 L560 255" fill="none" stroke="#ffffff" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"/>
    <polygon points="435,88 452,124 495,112 465,146 502,175 456,166 442,208 422,168 378,176 410,142 385,108 424,124" fill="#ffffff" stroke="#189cff" stroke-width="5" stroke-linejoin="round"/>
  </g>
  <g transform="translate(82, 42) rotate(-11)">
    <polygon points="0,14 78,0 90,62 12,76" fill="url(#blueTop)" stroke="#0d2a42" stroke-width="4" stroke-linejoin="round"/>
    <polygon points="12,76 90,62 90,82 12,96" fill="#085794" stroke="#0d2a42" stroke-width="4" stroke-linejoin="round"/>
    <line x1="12" y1="22" x2="36" y2="18" stroke="#c4f1ff" stroke-width="4" stroke-linecap="round"/>
    <circle cx="18" cy="36" r="3" fill="#ffffff"/>
  </g>
  <g transform="translate(310, 0) rotate(12)">
    <rect x="0" y="0" width="84" height="66" rx="4" fill="url(#grayTop)" stroke="#1b2428" stroke-width="4"/>
    <rect x="0" y="62" width="84" height="18" rx="2" fill="#525a5d" stroke="#1b2428" stroke-width="4"/>
    <circle cx="14" cy="14" r="3.5" fill="#464d50"/>
    <circle cx="70" cy="14" r="3.5" fill="#464d50"/>
    <circle cx="14" cy="52" r="3.5" fill="#464d50"/>
    <circle cx="70" cy="52" r="3.5" fill="#464d50"/>
  </g>
  <g transform="translate(432, 165) rotate(-8)">
    <rect x="0" y="0" width="110" height="96" rx="5" fill="url(#blueTop)" stroke="#0d2a42" stroke-width="4.5"/>
    <rect x="0" y="88" width="110" height="24" fill="#085794" stroke="#0d2a42" stroke-width="4.5"/>
    <path d="M16 18 L44 18 M16 32 L26 32" stroke="#d0f5ff" stroke-width="4.5" stroke-linecap="round"/>
  </g>
  <g transform="translate(65, 222) rotate(-4)">
    <rect x="0" y="0" width="112" height="92" rx="5" fill="url(#blueTop)" stroke="#0d2a42" stroke-width="4.5"/>
    <path d="M16 18 L48 18" stroke="#d0f5ff" stroke-width="4.5" stroke-linecap="round"/>
  </g>
  <g transform="translate(152, 12)">
    <path d="M170 128 C215 120, 232 90, 232 58" fill="none" stroke="#132219" stroke-width="26" stroke-linecap="round"/>
    <path d="M170 128 C215 120, 232 90, 232 58" fill="none" stroke="#e4edf0" stroke-width="18" stroke-linecap="round"/>
    <path d="M188 122 L192 104 M208 106 L218 94 M222 86 L236 82" stroke="#99acb3" stroke-width="3"/>
    <path d="M210 46 C206 18, 226 10, 232 28 C236 38, 246 38, 248 26 C252 10, 268 20, 260 50 C254 64, 218 64, 210 46 Z" fill="#e6eff2" stroke="#132219" stroke-width="5" stroke-linejoin="round"/>
    <ellipse cx="115" cy="186" rx="82" ry="76" fill="url(#robotBody)" stroke="#132219" stroke-width="6"/>
    <ellipse cx="115" cy="128" rx="76" ry="26" fill="#23b33a" stroke="#132219" stroke-width="6"/>
    <ellipse cx="105" cy="204" rx="14" ry="18" fill="#ffffff" opacity="0.9"/>
    <circle cx="152" cy="168" r="15" fill="#ffffff" stroke="#132219" stroke-width="4.5"/>
    <circle cx="152" cy="168" r="7" fill="#e62219"/>
    <circle cx="156" cy="212" r="15" fill="#ffffff" stroke="#132219" stroke-width="4.5"/>
    <circle cx="156" cy="212" r="7" fill="#e62219"/>
    <path d="M48 128 C44 48, 72 16, 114 16 C158 16, 184 50, 180 128 C144 142, 84 142, 48 128 Z" fill="url(#robotGlass)" stroke="#132219" stroke-width="6"/>
    <path d="M92 20 C96 4, 128 4, 134 20 Z" fill="#25ba3d" stroke="#132219" stroke-width="5.5" stroke-linejoin="round"/>
    <path d="M88 128 C88 106, 98 98, 106 94 C98 86, 98 68, 110 62 C126 54, 144 66, 140 84 C138 92, 134 94, 138 98 C148 104, 152 114, 152 128 Z" fill="#0b4675" opacity="0.88"/>
    <ellipse cx="116" cy="77" rx="7" ry="4" fill="#e0f9ff"/>
    <ellipse cx="131" cy="75" rx="6" ry="3.8" fill="#e0f9ff"/>
    <path d="M68 62 C72 42, 86 30, 102 28" fill="none" stroke="#ffffff" stroke-width="8" stroke-linecap="round" opacity="0.88"/>
    <circle cx="66" cy="82" r="5" fill="#ffffff" opacity="0.88"/>
    <circle cx="42" cy="166" r="24" fill="#23b33a" stroke="#132219" stroke-width="6"/>
    <path d="M30 184 C12 215, 16 250, 48 266" fill="none" stroke="#132219" stroke-width="26" stroke-linecap="round"/>
    <path d="M30 184 C12 215, 16 250, 48 266" fill="none" stroke="#e4edf0" stroke-width="18" stroke-linecap="round"/>
    <path d="M18 206 L32 212 M16 228 L31 230 M24 248 L38 242" stroke="#99acb3" stroke-width="3"/>
    <path d="M44 252 C64 246, 86 258, 76 284 C68 294, 52 292, 54 278 C56 268, 44 268, 40 278 C32 290, 16 276, 30 258 Z" fill="#e6eff2" stroke="#132219" stroke-width="5" stroke-linejoin="round"/>
    <g transform="translate(150, 212) rotate(-14)">
      <ellipse cx="44" cy="48" rx="46" ry="56" fill="#8b4d16" stroke="#132219" stroke-width="6"/>
      <ellipse cx="38" cy="24" rx="28" ry="18" fill="#b36c28"/>
      <line x1="20" y1="68" x2="66" y2="68" stroke="#5c300a" stroke-width="5" stroke-linecap="round"/>
      <line x1="24" y1="84" x2="62" y2="84" stroke="#5c300a" stroke-width="5" stroke-linecap="round"/>
    </g>
  </g>
  <rect width="560" height="320" fill="url(#heroFade)"/>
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
