const { invoke } = window.__TAURI__.core;

const versionEl = document.getElementById('version');
const notesEl = document.getElementById('notes');

invoke('take_whatsnew').then((w) => {
  if (!w) {
    versionEl.textContent = '';
    notesEl.textContent = 'No hay novedades pendientes.';
    return;
  }
  versionEl.textContent = 'Versión ' + w.version;
  notesEl.textContent = w.notes || 'Mejoras y correcciones generales.';
});
