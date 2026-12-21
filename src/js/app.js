/**
 * Main window entry point: navigation, window chrome, drag and drop and notices.
 */

import { api, isVideo } from './api.js';
import { $ } from './dom.js';
import { setupDownload } from './download.js';
import { setupEncode } from './encode.js';
import { setupFrames } from './frames.js';
import { hydrateIcons } from './icons.js';
import { setupInfo } from './info.js';
import { setupOutput } from './output.js';
import { enqueue, log, setupQueue } from './queue.js';
import { hasYtdlp, openSettings, setupSettings } from './settings.js';
import { loadSource, pause, setupSource } from './source.js';
import { t, translateDocument } from './i18n.js';

const PAGES = {
    encode: { title: 'title.encode', panel: 'encode' },
    download: { title: 'title.download', panel: null },
    frames: { title: 'title.frames', panel: 'frames' },
    info: { title: 'title.info', panel: 'info' },
};
const PANELS = ['encode', 'frames', 'info'];
const BUSY_TARGETS = { encode: '[data-page="encode"]', extract: '[data-page="frames"]', download: '[data-page="download"]', settings: '#open-settings' };
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');

let page = 'encode';
let noticeTimer = 0;

/**
 * Shows a short notice at the bottom of the window.
 * @param {string} text
 */
function toast(text) {
    $('notice').textContent = text;
    clearTimeout(noticeTimer);
    noticeTimer = setTimeout(() => {
        $('notice').textContent = '';
    }, 3200);
}

/**
 * Fades and slides an element in, unless the user prefers reduced motion.
 * @param {HTMLElement} el
 */
function reveal(el) {
    if (reducedMotion.matches) return;
    el.animate([{ opacity: 0, transform: 'translateY(10px)' }, { opacity: 1, transform: 'none' }], { duration: 260, easing: 'cubic-bezier(0.2, 0, 0, 1)' });
}

/**
 * Shows a spinner next to the sidebar entry that started a running process.
 * @param {keyof BUSY_TARGETS} source - Job kind, or `settings` for tool installs.
 * @param {boolean} busy
 */
function markBusy(source, busy) {
    document.querySelector(BUSY_TARGETS[source])?.setAttribute('aria-busy', String(busy));
}

/**
 * @param {keyof PAGES} next
 */
function go(next) {
    if (next === page) return;
    const fromWorkspace = page !== 'download';
    page = next;
    for (const button of document.querySelectorAll('[data-page]')) {
        if (button.dataset.page === next) button.setAttribute('aria-current', 'page');
        else button.removeAttribute('aria-current');
    }
    $('title').textContent = t(PAGES[next].title);
    $('workspace').hidden = next === 'download';
    $('download').hidden = next !== 'download';
    for (const id of PANELS) $(id).hidden = PAGES[next].panel !== id;
    if (next === 'download') pause();

    reveal($('title'));
    if (next === 'download') reveal($('download'));
    else reveal(fromWorkspace ? $(PAGES[next].panel) : $('workspace'));
}

async function pick() {
    const path = await api.pickVideo();
    if (path) await open(path);
}

async function open(path) {
    if ((await loadSource(path)) && page === 'download') go('encode');
}

function setupWindow() {
    const actions = { minimize: () => api.window.minimize(), maximize: () => api.window.toggleMaximize(), close: () => api.window.close() };
    for (const button of document.querySelectorAll('[data-window]')) {
        button.addEventListener('click', actions[button.dataset.window]);
    }
    for (const button of document.querySelectorAll('dialog [data-close]')) {
        button.addEventListener('click', () => button.closest('dialog').close());
    }
}

function setupFileDrop() {
    api.onFileDrop((event) => {
        if (event.type === 'enter') {
            document.body.classList.toggle('drag', event.paths.some(isVideo));
            return;
        }
        if (event.type === 'over') return;
        document.body.classList.remove('drag');
        if (event.type !== 'drop') return;
        const path = event.paths.find(isVideo);
        if (path) open(path);
        else toast(t('source.drop'));
    });
}

async function init() {
    translateDocument();
    hydrateIcons();
    api.platform().then((platform) => document.body.classList.add(`platform-${platform}`));
    setupWindow();
    for (const button of document.querySelectorAll('[data-page]')) {
        button.addEventListener('click', () => go(button.dataset.page));
    }
    $('pick').addEventListener('click', pick);

    setupQueue({ toast, onBusy: markBusy });
    setupSource({ toast, pick });
    setupOutput();
    setupEncode({ enqueue, toast });
    setupFrames({ enqueue, toast });
    setupInfo({ toast });
    setupDownload({ enqueue, toast, hasYtdlp, openSettings });
    setupFileDrop();
    await setupSettings({ log, toast, onBusy: markBusy });
    log(t('queue.ready'), 'success');
    const initial = await api.initialFile();
    if (initial) open(initial);
}

init();
