<script>
  // A marca: a onda ruidosa que sai limpa do outro lado.
  let { t = 28 } = $props();
</script>

<svg width={t} height={t} viewBox="0 0 64 64" aria-hidden="true">
  <rect width="64" height="64" rx="15" fill="#3a2a22" />
  <g stroke="#a08a80" stroke-width="3.4" stroke-linecap="round"><path d="M11 27v10M16.500 21v22M22 25v14M27.500 17v30" /></g>
  <g stroke="#f3c77a" stroke-width="5" stroke-linecap="round"><path d="M35 13v38M43.500 23v18M52 28.500v7" /></g>
</svg>

<style>svg { flex: none; }</style>
