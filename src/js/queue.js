/**
 * Processing queue: runs jobs in order, shows them in the drawer and keeps the journal.
 */

import { api } from './api.js';
import { $, h } from './dom.js';
import * as fmt from './format.js';
import { t } from './i18n.js';

const RUNNERS = { encode: api.encode, extract: api.extract, download: api.download };
const MAX_LOG_LINES = 500;

const els = { drawer: $('drawer'), jobs: $('jobs'), count: $('count'), button: $('queue-button'), log: $('log') };
const state = { items: [], running: false, current: null, nextId: 1, nodes: new Map() };
let notify = () => {};
let onBusy = () => {};

/* ===== Journal ===== */

const journal = { pending: [], scheduled: false };

/**
 * Appends a journal line; writes are batched once per frame and the history is capped.
 * @param {string} text
 * @param {''|'info'|'success'|'warning'|'error'} [level]
 */
export function log(text, level = '') {
    journal.pending.push({ text, level });
    if (journal.pending.length > MAX_LOG_LINES) journal.pending.splice(0, journal.pending.length - MAX_LOG_LINES);
    if (!journal.scheduled) {
        journal.scheduled = true;
        requestAnimationFrame(flushJournal);
    }
}

function flushJournal() {
    journal.scheduled = false;
    const el = els.log;
    const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight < 24;
    el.append(...journal.pending.splice(0).map(({ text, level }) => h('div', { className: level, text })));
    for (let extra = el.childElementCount - MAX_LOG_LINES; extra > 0; extra--) el.firstElementChild.remove();
    if (atBottom) el.scrollTop = el.scrollHeight;
}

/* ===== Rendering ===== */

function describe(item) {
    switch (item.status) {
        case 'pending':
            return t('queue.pending');
        case 'done':
            return t('queue.done');
        case 'cancelled':
            return t('queue.cancelled');
        case 'failed':
            return t('queue.failed', { error: item.error });
        default: {
            const p = item.progress ?? {};
            if (p.phase === 'postprocess') return t('queue.postprocess');
            const percent = p.percent == null ? '' : t('unit.percent', { value: Math.floor(p.percent) });
            const pace = p.rate != null ? fmt.rate(p.rate) : fmt.speed(p.speed);
            return fmt.joined(percent || t('queue.running'), pace, fmt.eta(p.etaSeconds));
        }
    }
}

function updateItem(item) {
    const node = state.nodes.get(item.id);
    if (!node) return;
    node.root.className = `job is-${item.status}`;
    node.status.textContent = describe(item);
    const percent = item.status === 'done' ? 100 : item.progress?.percent;
    if (percent == null && item.status === 'running') node.bar.removeAttribute('value');
    else node.bar.value = percent ?? 0;
    node.action.textContent = t(['pending', 'running'].includes(item.status) ? 'queue.cancel' : 'queue.remove');
}

function renderHeader() {
    const remaining = state.items.filter((item) => item.status === 'pending' || item.status === 'running').length;
    els.count.textContent = String(remaining);
    const percent = state.current?.progress?.percent;
    els.button.style.setProperty('--progress', state.current && percent != null ? String(percent / 100) : '0');
}

function render() {
    state.nodes.clear();
    if (!state.items.length) {
        els.jobs.replaceChildren(h('p.empty', { text: t('queue.empty') }));
    } else {
        els.jobs.replaceChildren(
            ...state.items.map((item) => {
                const status = h('span');
                const action = h('button', { type: 'button' });
                action.addEventListener('click', () => act(item));
                const bar = h('progress', { max: 100, value: 0 });
                bar.setAttribute('aria-label', t('queue.progressOf', { name: item.name }));
                const root = h(
                    'div.job',
                    {},
                    h('div.row.between', {}, h('div.grow', {}, h('b', { text: item.name }), h('p', { text: `${item.desc} · ` }, status)), action),
                    bar,
                );
                state.nodes.set(item.id, { root, status, bar, action });
                updateItem(item);
                return root;
            }),
        );
    }
    renderHeader();
}

/* ===== Running ===== */

function act(item) {
    if (item.status === 'running') {
        api.cancelTask();
        return;
    }
    state.items = state.items.filter((other) => other !== item);
    render();
}

async function run() {
    if (state.running) return;
    state.running = true;
    let item;
    while ((item = state.items.find((candidate) => candidate.status === 'pending'))) {
        item.status = 'running';
        state.current = item;
        onBusy(item.kind, true);
        render();
        try {
            await RUNNERS[item.kind](item.request);
            item.status = 'done';
            if (!els.drawer.open) notify(t('queue.toastDone', { name: item.name }));
        } catch (error) {
            item.status = error === 'Cancelled' ? 'cancelled' : 'failed';
            item.error = String(error);
            if (!els.drawer.open && item.status === 'failed') notify(t('queue.toastFailed', { name: item.name }));
        }
        state.current = null;
        onBusy(item.kind, false);
        render();
        api.taskbarProgress(null);
    }
    state.running = false;
}

const progress = { latest: null, scheduled: false };

function onProgress(update) {
    progress.latest = update;
    if (progress.scheduled) return;
    progress.scheduled = true;
    requestAnimationFrame(() => {
        progress.scheduled = false;
        const item = state.current;
        if (!item) return;
        item.progress = progress.latest;
        updateItem(item);
        renderHeader();
        api.taskbarProgress(item.progress.percent ?? null);
    });
}

/**
 * Adds a job, opens the drawer and starts processing if idle.
 * @param {{kind: string, name: string, desc: string, request: Object}} job
 */
export function enqueue(job) {
    state.items.push({ ...job, id: state.nextId++, status: 'pending', progress: null });
    render();
    log(t('queue.added', { name: job.name }), 'info');
    if (!els.drawer.open) openDrawer();
    run();
}

function openDrawer() {
    els.drawer.showModal();
    els.drawer.focus();
}

/**
 * @param {Object} ctx
 * @param {(message: string) => void} ctx.toast
 * @param {(kind: string, busy: boolean) => void} ctx.onBusy - Told when a job of `kind` starts and stops.
 */
export function setupQueue({ toast, onBusy: busy }) {
    notify = toast;
    onBusy = busy;
    els.button.addEventListener('click', openDrawer);
    api.on('task-progress', onProgress);
    api.on('terminal-message', ({ text, level }) => log(text, level));
    render();
}
