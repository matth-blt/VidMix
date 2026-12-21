/**
 * First-run wizard: checks the binaries and downloads the missing ones.
 */

import { api } from './api.js';
import { refs } from './dom.js';
import * as fmt from './format.js';
import { hydrateIcons } from './icons.js';
import { t, translateDocument } from './i18n.js';

translateDocument();
hydrateIcons();

const tools = Object.fromEntries(
    [...document.querySelectorAll('[data-binary]')].map((el) => [el.dataset.binary, { ...refs(el), found: false, busy: false }]),
);
tools.ffmpeg.install = api.downloadFfmpeg;
tools.ytdlp.install = api.downloadYtdlp;

const buttons = {
    skip: document.getElementById('btn-skip'),
    downloadAll: document.getElementById('btn-download-all'),
    continue: document.getElementById('btn-continue'),
    close: document.getElementById('btn-close'),
};
let busy = false;

function renderTool(tool, found, info) {
    tool.found = found;
    tool.state.textContent = found ? t('settings.installed', { source: info.isSystem ? t('settings.system') : 'VidMix' }) : t('settings.missing');
    tool.state.className = found ? 'is-found' : 'is-missing';
    tool.path.textContent = found ? info.path : '';
    tool.bar.hidden = true;
    tool.button.hidden = found;
    tool.button.textContent = t('common.download');
}

function renderActions() {
    buttons.downloadAll.hidden = Object.values(tools).every((tool) => tool.found);
    buttons.continue.hidden = !tools.ffmpeg.found;
    for (const button of [buttons.skip, buttons.downloadAll, buttons.continue]) button.disabled = busy;
    for (const tool of Object.values(tools)) tool.button.disabled = busy;
}

function render(report) {
    renderTool(tools.ffmpeg, report.ffmpeg.found && report.ffprobe.found, report.ffmpeg);
    renderTool(tools.ytdlp, report.ytdlp.found, report.ytdlp);
    renderActions();
}

/**
 * @param {Object} tool - Entry of `tools`.
 * @returns {Promise<boolean>} Whether the install succeeded.
 */
async function install(tool) {
    tool.busy = true;
    tool.button.hidden = true;
    tool.bar.hidden = false;
    tool.bar.value = 0;
    tool.state.textContent = t('settings.connecting');
    tool.state.className = '';
    try {
        render(await tool.install());
        return true;
    } catch (error) {
        tool.bar.hidden = true;
        tool.state.textContent = t('setup.failed');
        tool.state.className = 'is-missing';
        tool.path.textContent = String(error);
        tool.button.hidden = false;
        tool.button.textContent = t('setup.retry');
        return false;
    } finally {
        tool.busy = false;
    }
}

async function run(task) {
    busy = true;
    renderActions();
    try {
        await task();
    } finally {
        busy = false;
        renderActions();
    }
}

for (const tool of Object.values(tools)) {
    tool.button.addEventListener('click', () => run(() => install(tool)));
}
buttons.downloadAll.addEventListener('click', () =>
    run(async () => {
        for (const tool of Object.values(tools)) {
            if (!tool.found && !(await install(tool))) break;
        }
    }),
);
buttons.skip.addEventListener('click', () => api.launchMainApp());
buttons.continue.addEventListener('click', () => api.launchMainApp());
buttons.close.addEventListener('click', () => api.window.close());

api.on('download-binary-progress', ({ name, stage, progress, received, total }) => {
    const tool = tools[name];
    if (!tool?.busy) return;
    tool.bar.value = progress;
    tool.state.textContent =
        stage === 'extract'
            ? t('settings.extracting')
            : fmt.joined(t('unit.percent', { value: progress }), received != null ? `${fmt.size(received)}${total ? ` / ${fmt.size(total)}` : ''}` : '');
});

api.checkBinaries().then(render);
