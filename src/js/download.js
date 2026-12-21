/**
 * Download page: yt-dlp jobs.
 */

import { api } from './api.js';
import { $, h, remembered } from './dom.js';
import * as fmt from './format.js';
import { t } from './i18n.js';

const els = {
    form: $('download'),
    url: $('url'),
    kind: $('kind'),
    best: $('best'),
    custom: $('custom-format'),
    list: $('list-formats'),
    formats: $('formats'),
    dest: $('download-dest'),
};
const chosen = remembered('download.dir');
let defaultDir = null;

function destination() {
    return chosen.get() || defaultDir;
}

function renderDest() {
    const change = h('button.link', { type: 'button', text: t('common.change') });
    change.addEventListener('click', async () => {
        const dir = await api.pickFolder();
        if (dir) {
            chosen.set(dir);
            renderDest();
        }
    });
    els.dest.replaceChildren(destination() ? t('download.savedIn', { dir: destination() }) : t('download.chooseFolder'), change);
}

/** @returns {?URL} The URL typed by the user, when it is a valid http(s) link. */
function parsedUrl() {
    try {
        const url = new URL(els.url.value.trim());
        return ['http:', 'https:'].includes(url.protocol) && url.hostname ? url : null;
    } catch {
        return null;
    }
}

/**
 * @param {Object} ctx
 * @param {(job: Object) => void} ctx.enqueue
 * @param {(message: string) => void} ctx.toast
 * @param {() => boolean} ctx.hasYtdlp - Whether yt-dlp is installed.
 * @param {() => void} ctx.openSettings
 */
export function setupDownload({ enqueue, toast, hasYtdlp, openSettings }) {
    api.downloadDir()
        .then((dir) => {
            defaultDir = dir;
        })
        .catch(() => {})
        .finally(renderDest);

    els.kind.addEventListener('change', () => {
        els.best.parentElement.hidden = els.kind.value === 'audio';
    });
    els.url.addEventListener('input', () => els.url.setCustomValidity(''));

    els.list.addEventListener('click', async () => {
        const url = parsedUrl();
        if (!url) {
            toast(t('download.pasteFirst'));
            return;
        }
        els.list.disabled = true;
        els.formats.textContent = t('download.searching');
        try {
            els.formats.textContent = await api.fetchFormats(url.href);
        } catch (error) {
            els.formats.textContent = String(error);
        } finally {
            els.list.disabled = false;
        }
    });

    els.form.addEventListener('submit', (event) => {
        event.preventDefault();
        const url = parsedUrl();
        if (!url) {
            els.url.setCustomValidity(t('download.invalidUrl'));
            els.url.reportValidity();
            return;
        }
        if (!hasYtdlp()) {
            toast(t('download.noYtdlp'));
            openSettings();
            return;
        }
        if (!destination()) {
            toast(t('download.chooseFolderFirst'));
            return;
        }
        const custom = els.custom.value.trim();
        const content = els.kind.value;
        enqueue({
            kind: 'download',
            name: `${url.hostname.replace(/^www\./, '')}${url.pathname === '/' ? '' : url.pathname}${url.search}`,
            desc: custom ? t('download.customDesc', { format: custom }) : fmt.joined(els.kind.selectedOptions[0].text, content === 'audio' ? 'MP3' : els.best.selectedOptions[0].text),
            request: {
                url: url.href,
                outputDir: destination(),
                content,
                maxHeight: content !== 'audio' && els.best.value ? Number(els.best.value) : null,
                customFormat: custom || null,
            },
        });
        els.url.value = '';
    });
}
