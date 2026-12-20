const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ '&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;' }[c]));

export function renderAssetTypePicker({ rowIndex, value, options, search = '', open = false }) {
  const term = String(search || '').trim().toLowerCase();
  const filtered = options.filter((opt) => {
    if (!term) return true;
    const hay = `${opt.legendValue} ${opt.label} ${opt.id} ${opt.kind}`.toLowerCase();
    return hay.includes(term);
  });
  const selected = options.find((o) => o.legendValue === value);
  return `
    <div class="asset-picker" data-asset-picker="${rowIndex}">
      <button type="button" class="asset-picker-toggle" data-asset-toggle="${rowIndex}">
        <span class="asset-picker-value">${esc(value || 'Select type...')}</span>
        <span class="asset-picker-caret">▾</span>
      </button>
      ${open ? `
      <div class="asset-picker-popover">
        <input class="asset-picker-search" data-asset-search="${rowIndex}" value="${esc(search)}" placeholder="Search assets..." />
        <div class="asset-picker-list">
          ${filtered.map((opt) => `
            <button type="button" class="asset-picker-option ${opt.legendValue === value ? 'active' : ''}" data-asset-pick="${rowIndex}" data-value="${esc(opt.legendValue)}">
              <span class="asset-picker-opt-value">${esc(opt.legendValue)}</span>
              <span class="asset-picker-opt-label">${esc(opt.label)}</span>
              <span class="asset-picker-opt-kind">${esc(opt.kind)}</span>
            </button>`).join('') || `<div class="muted small" style="padding:8px;">No results</div>`}
        </div>
      </div>` : ''}
      ${selected ? `<div class="asset-picker-hint muted small">${esc(selected.label)}</div>` : ''}
    </div>
  `;
}

export function bindAssetTypePicker(root, { rowIndex, onToggle, onSearch, onPick }) {
  const toggle = root.querySelector(`[data-asset-toggle="${rowIndex}"]`);
  if (toggle) toggle.addEventListener('click', (e) => { e.preventDefault(); e.stopPropagation(); onToggle(); });

  const search = root.querySelector(`[data-asset-search="${rowIndex}"]`);
  if (search) {
    search.addEventListener('input', () => onSearch(search.value || ''));
    search.addEventListener('click', (e) => e.stopPropagation());
    // focus after render
    setTimeout(() => {
      search.focus();
      const end = search.value.length;
      search.setSelectionRange(end, end);
    }, 0);
  }

  root.querySelectorAll(`[data-asset-pick="${rowIndex}"]`).forEach((btn) => {
    btn.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      onPick(btn.getAttribute('data-value') || '');
    });
  });
}
