(function() {
  const root = document.documentElement;
  const savedTheme = localStorage.getItem('liuli_doc_theme');
  if (savedTheme) {
    root.setAttribute('data-theme', savedTheme);
  } else if (window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches) {
    root.setAttribute('data-theme', 'light');
  }
  if (localStorage.getItem('liuli_doc_wide') === '1') root.classList.add('wide-mode');
  if (localStorage.getItem('liuli_doc_fontlg') === '1') root.classList.add('font-lg');

  window.toggleDocTheme = function() {
    const next = root.getAttribute('data-theme') === 'light' ? 'dark' : 'light';
    root.setAttribute('data-theme', next);
    localStorage.setItem('liuli_doc_theme', next);
  };
  window.toggleWideMode = function(btn) {
    const on = root.classList.toggle('wide-mode');
    localStorage.setItem('liuli_doc_wide', on ? '1' : '0');
    if (btn) btn.classList.toggle('active', on);
  };
  window.toggleFontComfort = function(btn) {
    const on = root.classList.toggle('font-lg');
    localStorage.setItem('liuli_doc_fontlg', on ? '1' : '0');
    if (btn) btn.classList.toggle('active', on);
  };
  window.toggleSidebar = function() {
    document.getElementById('sidebar').classList.toggle('open');
  };

  window.showToast = function(msg) {
    let t = document.getElementById('docToast');
    if (!t) {
      t = document.createElement('div');
      t.id = 'docToast';
      t.className = 'toast-bar';
      document.body.appendChild(t);
    }
    t.textContent = msg;
    t.classList.add('show');
    clearTimeout(window._toastTid);
    window._toastTid = setTimeout(() => t.classList.remove('show'), 1800);
  };

  window.copyCode = function(btn) {
    const code = btn.closest('.code-wrap').querySelector('pre code').innerText;
    if (navigator.clipboard) {
      navigator.clipboard.writeText(code).then(() => {
        btn.textContent = '已复制 ✓';
        setTimeout(() => { btn.textContent = '复制'; }, 1400);
      });
    }
  };

  document.addEventListener('DOMContentLoaded', () => {
    // Preserve sidebar scroll position & accordion groups across navigation
    const sb = document.getElementById('sidebar');
    if (sb) {
      let fromSb = false;
      try {
        fromSb = sessionStorage.getItem('liuli_nav_from_sidebar') === '1';
        sessionStorage.removeItem('liuli_nav_from_sidebar');
        const y = sessionStorage.getItem('liuli_sidebar_scroll');
        if (fromSb && y !== null) {
          sb.scrollTop = parseInt(y, 10) || 0;
        }
      } catch (_) {}

      const activeLink = sb.querySelector('.nav-link.active');
      if (activeLink && !fromSb) {
        const savedY = (() => { try { return sessionStorage.getItem('liuli_sidebar_scroll'); } catch (_) { return null; } })();
        if (savedY === null) {
          activeLink.scrollIntoView({ block: 'center' });
        } else {
          sb.scrollTop = parseInt(savedY, 10) || 0;
          const sr = sb.getBoundingClientRect();
          const ar = activeLink.getBoundingClientRect();
          if (ar.top < sr.top || ar.bottom > sr.bottom) {
            activeLink.scrollIntoView({ block: 'center' });
          }
        }
      }

      sb.addEventListener('scroll', () => {
        try { sessionStorage.setItem('liuli_sidebar_scroll', String(sb.scrollTop)); } catch (_) {}
      }, { passive: true });

      sb.querySelectorAll('details[data-sub-id]').forEach((det) => {
        det.addEventListener('toggle', () => {
          try {
            const map = JSON.parse(sessionStorage.getItem('liuli_nav_subs') || '{}');
            map[det.getAttribute('data-sub-id')] = det.open;
            sessionStorage.setItem('liuli_nav_subs', JSON.stringify(map));
          } catch (_) {}
        });
      });

      sb.querySelectorAll('a.nav-link').forEach((lnk) => {
        const markFromSb = () => {
          try {
            sessionStorage.setItem('liuli_sidebar_scroll', String(sb.scrollTop));
            sessionStorage.setItem('liuli_nav_from_sidebar', '1');
          } catch (_) {}
        };
        lnk.addEventListener('mousedown', markFromSb);
        lnk.addEventListener('click', markFromSb);
      });
    }

    // Top scroll progress bar & Scroll-Spy TOC
    const bar = document.getElementById('scrollProgress');
    const tocLinks = Array.from(document.querySelectorAll('.toc a[href^="#"]'));
    const headings = tocLinks.map((a) => document.getElementById(a.getAttribute('href').slice(1))).filter(Boolean);
    function onScroll() {
      const doc = document.documentElement;
      const max = (doc.scrollHeight - doc.clientHeight) || 1;
      if (bar) bar.style.width = Math.min(100, (window.scrollY / max) * 100) + '%';
      let cur = headings[0];
      for (const h of headings) {
        if (h.getBoundingClientRect().top <= 110) cur = h;
      }
      tocLinks.forEach((a) => a.classList.toggle('active', cur && a.getAttribute('href') === '#' + cur.id));
    }
    window.addEventListener('scroll', onScroll, { passive: true });
    onScroll();

    // Synced Tabs (if user clicks "2. 事件响应" in one box, remember preference)
    document.querySelectorAll('.tabs-box').forEach((box) => {
      const btns = box.querySelectorAll('.tab-btn');
      const panels = box.querySelectorAll('.tab-panel');
      btns.forEach((btn) => {
        btn.addEventListener('click', () => {
          const idx = btn.getAttribute('data-tidx');
          btns.forEach((b) => b.classList.toggle('active', b === btn));
          panels.forEach((p) => {
            const on = p.getAttribute('data-pidx') === idx;
            p.classList.toggle('active', on);
            if (on) p.removeAttribute('hidden'); else p.setAttribute('hidden', '');
          });
        });
      });
    });

    // Anchor copy toast
    document.querySelectorAll('.anchor-link').forEach((a) => {
      a.addEventListener('click', () => {
        if (navigator.clipboard) {
          navigator.clipboard.writeText(location.href.split('#')[0] + a.getAttribute('href'));
          window.showToast('小节链接已复制');
        }
      });
    });

    // Live inline filter for cards & table rows
    document.querySelectorAll('[data-filter-input]').forEach((inp) => {
      const items = document.querySelectorAll('[data-filterable]');
      inp.addEventListener('input', () => {
        const q = inp.value.trim().toLowerCase();
        items.forEach((el) => {
          const ok = !q || el.innerText.toLowerCase().includes(q);
          el.style.display = ok ? '' : 'none';
        });
      });
    });

    // Persistent interactive checkboxes on porting signoff
    document.querySelectorAll('[data-signoff-list]').forEach((ul, lidx) => {
      const pageKey = 'liuli_signoff_' + location.pathname + '_' + lidx;
      let saved = {};
      try { saved = JSON.parse(localStorage.getItem(pageKey) || '{}'); } catch (_) {}
      ul.querySelectorAll('.interactive-chk').forEach((chk, idx) => {
        if (saved[idx] !== undefined) chk.checked = !!saved[idx];
        chk.addEventListener('change', () => {
          saved[idx] = chk.checked;
          localStorage.setItem(pageKey, JSON.stringify(saved));
        });
      });
    });
  });

  // Command Palette Search (Cmd/Ctrl+K or /)
  const backdrop = document.getElementById('searchBackdrop');
  const input = document.getElementById('searchInput');
  const list = document.getElementById('searchResults');
  const prefix = root.getAttribute('data-root') || '';
  let selIdx = 0;

  function escHtml(s) {
    return String(s).replace(/[&<>"']/g, (c) => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
  }
  window.openSearch = function() {
    backdrop.classList.add('open');
    input.focus();
    selIdx = 0;
    renderResults(input.value);
  };
  window.closeSearch = function() { backdrop.classList.remove('open'); };
  backdrop.addEventListener('click', (e) => { if (e.target === backdrop) closeSearch(); });

  document.addEventListener('keydown', (e) => {
    const inField = document.activeElement && ['INPUT', 'TEXTAREA', 'SELECT'].includes(document.activeElement.tagName);
    if ((e.key === '/' && !inField) || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k')) {
      e.preventDefault();
      openSearch();
      return;
    }
    if (backdrop.classList.contains('open')) {
      const items = list.querySelectorAll('.search-item');
      if (e.key === 'Escape') { closeSearch(); return; }
      if (e.key === 'ArrowDown' && items.length) { e.preventDefault(); selIdx = (selIdx + 1) % items.length; updateSel(items); }
      else if (e.key === 'ArrowUp' && items.length) { e.preventDefault(); selIdx = (selIdx + items.length - 1) % items.length; updateSel(items); }
      else if (e.key === 'Enter' && items[selIdx]) { e.preventDefault(); location.href = items[selIdx].getAttribute('href'); }
      return;
    }
    if (!inField && (e.key === '[' || e.key === ']')) {
      const pagerLinks = document.querySelectorAll('.pager a');
      const target = e.key === '[' ? document.querySelector('.pager a[data-dir="prev"]') : document.querySelector('.pager a[data-dir="next"]');
      if (target) location.href = target.getAttribute('href');
    }
  });

  function updateSel(items) {
    items.forEach((it, i) => {
      it.classList.toggle('active', i === selIdx);
      if (i === selIdx) it.scrollIntoView({ block: 'nearest' });
    });
  }

  input.addEventListener('input', () => { selIdx = 0; renderResults(input.value); });

  function renderResults(q) {
    const idx = window.LIULI_DOC_INDEX || [];
    const terms = q.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const hits = [];
    for (const item of idx) {
      const hay = (item.title + ' ' + item.headings + ' ' + item.text).toLowerCase();
      if (!terms.length || terms.every((t) => hay.includes(t))) hits.push(item);
      if (hits.length >= 16) break;
    }
    if (!hits.length) {
      list.innerHTML = '<div style="padding:14px;color:var(--text-muted)">未找到匹配的文档章节、控件或 API</div>';
      return;
    }
    list.innerHTML = hits.map((item, i) => {
      let titleH = escHtml(item.section + ' · ' + item.title);
      let snipH = escHtml(item.text.slice(0, 120));
      for (const t of terms) {
        const re = new RegExp('(' + t.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + ')', 'gi');
        titleH = titleH.replace(re, '<mark>$1</mark>');
        snipH = snipH.replace(re, '<mark>$1</mark>');
      }
      return `<a class="search-item${i === 0 ? ' active' : ''}" href="${escHtml(prefix + item.url)}">
        <div class="search-item-title">${titleH}</div>
        <div class="search-item-snippet">${snipH}...</div>
      </a>`;
    }).join('');
  }
})();
