const { invoke } = window.__TAURI__.core;

const form = document.getElementById('search-form');
const input = document.getElementById('search');
const tiles = document.getElementById('tiles');

form.addEventListener('submit', (e) => {
  e.preventDefault();
  const value = input.value.trim();
  if (value) invoke('navigate', { input: value });
});

const LINKS = [
  { label: 'Inicio', target: 'https://github.com', icon: 'home' },
  { label: 'Notificaciones', target: 'https://github.com/notifications', icon: 'bell' },
  { label: 'Pull requests', target: 'https://github.com/pulls', icon: 'merge' },
  { label: 'Issues', target: 'https://github.com/issues', icon: 'dot' },
  { label: 'Explorar', target: 'https://github.com/explore', icon: 'compass' },
  { label: 'Contraseñas', target: 'gitlite://passwords', icon: 'key' },
];

const ICONS = {
  home: '<path d="M4 11l8-7 8 7v9a1 1 0 0 1-1 1h-5v-6H10v6H5a1 1 0 0 1-1-1z" fill="currentColor"/>',
  bell: '<path d="M12 3a5 5 0 0 0-5 5v3.5L5 15h14l-2-3.5V8a5 5 0 0 0-5-5z" fill="currentColor"/><path d="M10 18a2 2 0 0 0 4 0" fill="none" stroke="currentColor" stroke-width="1.6"/>',
  merge: '<circle cx="7" cy="6" r="2" fill="none" stroke="currentColor" stroke-width="1.8"/><circle cx="7" cy="18" r="2" fill="none" stroke="currentColor" stroke-width="1.8"/><circle cx="17" cy="18" r="2" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M7 8v6m10 2v-3a4 4 0 0 0-4-4h-1" fill="none" stroke="currentColor" stroke-width="1.8"/>',
  dot: '<circle cx="12" cy="12" r="7" fill="none" stroke="currentColor" stroke-width="1.8"/><circle cx="12" cy="12" r="2.4" fill="currentColor"/>',
  compass: '<circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M15 9l-2 6-4-2 2-6z" fill="currentColor"/>',
  key: '<circle cx="8" cy="12" r="4" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M12 12h9m-3 0v3m-3-3v2" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/>',
};

tiles.replaceChildren(
  ...LINKS.map(({ label, target, icon }) => {
    const a = document.createElement('div');
    a.className = 'tile';

    const ic = document.createElement('div');
    ic.className = 'ic';
    ic.innerHTML = `<svg viewBox="0 0 24 24" width="18" height="18">${ICONS[icon]}</svg>`;

    const lbl = document.createElement('div');
    lbl.className = 'lbl';
    lbl.textContent = label;

    a.append(ic, lbl);
    a.addEventListener('click', () => invoke('navigate', { input: target }));
    return a;
  })
);
