/**
 * Destination folder shared by encodes and extractions: the source folder unless the user picked another.
 */

import { api } from './api.js';
import { dirName, h, remembered } from './dom.js';
import { onSourceChange, source } from './source.js';
import { t } from './i18n.js';

const chosen = remembered('output.dir');

/** @returns {?string} Folder receiving the files, or null before a video is loaded. */
export function outputDir() {
    return chosen.get() || (source.path ? dirName(source.path) : null);
}

function render() {
    const dir = outputDir();
    for (const line of document.querySelectorAll('[data-dest]')) {
        const change = h('button.link', { type: 'button', text: t('common.change') });
        change.addEventListener('click', pick);
        const parts = [dir ? t('output.in', { dir }) : t('output.inSource'), change];
        if (chosen.get()) {
            const reset = h('button.link', { type: 'button', text: t('output.sourceFolder') });
            reset.addEventListener('click', () => {
                chosen.set('');
                render();
            });
            parts.push(' · ', reset);
        }
        line.replaceChildren(...parts);
    }
}

async function pick() {
    const dir = await api.pickFolder();
    if (!dir) return;
    chosen.set(dir);
    render();
}

/** Renders the destination lines and keeps them in sync with the source. */
export function setupOutput() {
    onSourceChange(render);
    render();
}
