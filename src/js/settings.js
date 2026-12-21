/**
 * Settings dialog: external tools and app information; also feeds the sidebar status.
 */

import { api } from './api.js';
import { $, h, refs } from './dom.js';
import * as fmt from './format.js';
import { t } from './i18n.js';

const els = { dialog: $('settings'), status: $('tools-status'), binPath: $('bin-path'), openBin: $('open-bin'), version: $('version') };
const tools = Object.fromEntries(
    [...els.dialog.querySelectorAll('[data-tool]')].map((el) => [el.dataset.tool, { ...refs(el), busy: false }]),
);
tools.ffmpeg.install.dataset.action = 'downloadFfmpeg';
tools.ytdlp.install.dataset.action = 'downloadYtdlp';

let report = null;

/** @returns {boolean} Whether yt-dlp is available. */
export function hasYtdlp() {
    return Boolean(report?.ytdlp.found);
}

function renderTool(tool, found, info) {
    tool.state.textContent = found ? t('settings.installed', { source: info.isSystem ? t('settings.system') : 'VidMix' }) : t('settings.missing');
    tool.state.className = found ? 'is-found' : 'is-missing';
    tool.path.textContent = found ? info.path : t('settings.missingHelp');
    tool.bar.hidden = true;
    tool.install.disabled = false;
    tool.install.textContent = t(found ? 'settings.reinstall' : 'common.download');
}

function render(next) {
    report = next;
    renderTool(tools.ffmpeg, report.ffmpeg.found && report.ffprobe.found, report.ffmpeg);
    renderTool(tools.ytdlp, report.ytdlp.found, report.ytdlp);
    const line = (name, found) => h(found ? 'div' : 'div.is-missing', { text: t(found ? 'tools.ready' : 'tools.missing', { name }) });
    els.status.replaceChildren(line('FFmpeg', report.ffmpeg.found && report.ffprobe.found), line('yt-dlp', report.ytdlp.found));
}

function onInstallProgress({ name, stage, progress, received, total }) {
    const tool = tools[name];
    if (!tool?.busy) return;
    tool.bar.hidden = false;
    tool.bar.value = progress;
    tool.install.textContent =
        stage === 'extract'
            ? t('settings.extracting')
            : fmt.joined(t('settings.downloading', { percent: t('unit.percent', { value: progress }) }), received != null ? `${fmt.size(received)}${total ? ` / ${fmt.size(total)}` : ''}` : '');
}

/** Opens the settings dialog. */
export function openSettings() {
    els.dialog.showModal();
    els.dialog.focus();
}

/**
 * @param {Object} ctx
 * @param {(text: string, level?: string) => void} ctx.log
 * @param {(message: string) => void} ctx.toast
 * @param {(source: string, busy: boolean) => void} ctx.onBusy - Told when a tool download starts and stops.
 */
export async function setupSettings({ log, toast, onBusy }) {
    $('open-settings').addEventListener('click', openSettings);
    api.on('download-binary-progress', onInstallProgress);

    for (const tool of Object.values(tools)) {
        tool.install.addEventListener('click', async () => {
            tool.busy = true;
            onBusy('settings', true);
            tool.install.disabled = true;
            tool.install.textContent = t('settings.connecting');
            try {
                render(await api[tool.install.dataset.action]());
                toast(t('settings.toolInstalled'));
            } catch (error) {
                render(await api.checkBinaries());
                tool.path.textContent = String(error);
                tool.state.className = 'is-missing';
            } finally {
                tool.busy = false;
                onBusy('settings', Object.values(tools).some((other) => other.busy));
            }
        });
    }

    els.openBin.addEventListener('click', () => api.openBinFolder().catch((error) => toast(String(error))));
    api.binPath().then((path) => {
        els.binPath.textContent = path;
    });
    api.appVersion().then((version) => {
        els.version.textContent = `v${version}`;
    });

    try {
        render(await api.checkBinaries());
        if (!report.ffmpeg.found) log(t('settings.ffmpegMissing'), 'warning');
    } catch (error) {
        log(t('settings.checkFailed', { error }), 'error');
    }
}
