<template>
  <svg class="woven-emblem" viewBox="0 0 200 160" fill="none" aria-hidden="true">
    <defs>
      <linearGradient id="ribbon-gold" x1="20" y1="20" x2="175" y2="145" gradientUnits="userSpaceOnUse"><stop stop-color="#FFD86B"/><stop offset="1" stop-color="#E8A90A"/></linearGradient>
      <linearGradient id="ribbon-green" x1="65" y1="10" x2="140" y2="155" gradientUnits="userSpaceOnUse"><stop stop-color="#79B99A"/><stop offset="1" stop-color="#28784E"/></linearGradient>
      <linearGradient id="ribbon-red" x1="110" y1="15" x2="180" y2="140" gradientUnits="userSpaceOnUse"><stop stop-color="#EC9B8C"/><stop offset="1" stop-color="#C95043"/></linearGradient>
      <filter id="ribbon-shadow" x="0" y="0" width="200" height="180" filterUnits="userSpaceOnUse"><feDropShadow dx="0" dy="7" stdDeviation="5" flood-color="#765A23" flood-opacity=".13"/></filter>
    </defs>
    <g class="emblem-ribbons" transform="translate(100 80) rotate(-14) translate(-100 -80)" filter="url(#ribbon-shadow)">
      <rect x="34" y="34" width="132" height="25" rx="5" fill="url(#ribbon-gold)"/>
      <rect x="34" y="76" width="132" height="25" rx="5" fill="url(#ribbon-gold)"/>
      <rect x="64" y="15" width="25" height="126" rx="5" fill="url(#ribbon-green)"/>
      <rect x="111" y="15" width="25" height="126" rx="5" fill="url(#ribbon-red)"/>
      <path d="M64 34h25v25H64zM111 76h25v25h-25z" fill="url(#ribbon-gold)"/>
      <path d="M64 59h25v5H64zM111 101h25v5h-25z" fill="#684722" fill-opacity=".13"/>
      <path d="M89 76h5v25h-5zM136 34h5v25h-5z" fill="#684722" fill-opacity=".1"/>
    </g>
    <path d="M162 18v12m-6-6h12M32 115v8m-4-4h8" stroke="#B89035" stroke-width="2" stroke-linecap="round" opacity=".6"/>
    <circle cx="166" cy="118" r="3" fill="#7CA78A" opacity=".55"/>
  </svg>
</template>
