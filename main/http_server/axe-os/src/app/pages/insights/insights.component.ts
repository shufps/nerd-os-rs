import { AfterViewInit, Component, ElementRef, OnDestroy, ViewChild } from '@angular/core';
import { HttpClient } from '@angular/common/http';
import { TranslateService } from '@ngx-translate/core';
import { NbThemeService } from '@nebular/theme';
import { Subscription, timer } from 'rxjs';
import { Chart } from 'chart.js/auto';
import { IInsights, IInsightsChip, IInsightsPool } from '../../models/IInsights';
import { HumanReadablePipe } from '../../pipes/human-readable';

/** The best nonce of a 5 s history sample. */
interface Point {
  t: number;      // client ms
  diff: number;
  chip: number;
}

const POLL_MS = 5000;
/** Samples per request (the firmware's maximum). */
const PAGE = 1000;
/** Pages per poll while the firmware has more (a full day is 18). */
const MAX_PAGES = 20;
/** The time ranges to pick from, in hours. */
export const RANGES = [1, 6, 24];

/** Chip colours of the scatter plot (repeat beyond 12 chips). */
const HIDDEN_KEY = 'insightsHiddenDatasets';

/** The stored legend toggles; anything but an object of booleans counts as none. */
function loadHidden(): Record<string, boolean> {
  try {
    const v = JSON.parse(localStorage.getItem(HIDDEN_KEY) ?? '{}');
    if (v && typeof v === 'object' && !Array.isArray(v)) {
      return Object.fromEntries(Object.entries(v).filter(([, b]) => typeof b === 'boolean')) as Record<string, boolean>;
    }
  } catch {}
  return {};
}

const CHIP_COLORS = [
  '#f59e0b', '#38bdf8', '#a78bfa', '#34d399', '#f472b6', '#facc15',
  '#60a5fa', '#fb7185', '#4ade80', '#c084fc', '#2dd4bf', '#fb923c',
];
/** The same for the Light theme: darker, at least 3:1 on white. */
const CHIP_COLORS_LIGHT = [
  '#b45309', '#0284c7', '#7c3aed', '#059669', '#db2777', '#475569',
  '#2563eb', '#e11d48', '#15803d', '#9333ea', '#0f766e', '#c2410c',
];
const chipColors = (theme?: string) => (theme === 'default' ? CHIP_COLORS_LIGHT : CHIP_COLORS);

@Component({
  selector: 'ngx-insights',
  templateUrl: './insights.component.html',
  styleUrls: ['./insights.component.scss'],
})
export class InsightsComponent implements AfterViewInit, OnDestroy {
  @ViewChild('scatter') scatterRef?: ElementRef<HTMLCanvasElement>;

  info?: IInsights;
  error = false;
  chipColors = CHIP_COLORS;
  readonly ranges = RANGES;
  rangeHours = Number(localStorage.getItem('insightsRangeHours')) || 1;
  /** Legend toggles by dataset key (chip0…, pool, network, best), kept like the dashboard chart's. */
  private hidden: Record<string, boolean> = loadHidden();
  /** A Gaia theme: the header as on the Gaia dashboard (as HomeShellComponent). */
  gaia = false;

  private points: Point[] = [];
  /** Time of the newest sample asked for (client ms): the next start. */
  private last = 0;
  private chart?: Chart;
  private sub?: Subscription;
  private busy = false;
  private themeSub?: Subscription;

  constructor(
    private http: HttpClient,
    private translate: TranslateService,
    private themeService: NbThemeService,
  ) {
    const isGaia = (name?: string) => name === 'gaia' || name === 'gaia-dark';
    this.gaia = isGaia(this.themeService.currentTheme);
    this.chipColors = chipColors(this.themeService.currentTheme);
    this.themeSub = this.themeService.onThemeChange().subscribe(t => {
      // the app may switch the theme during a change detection pass (at
      // startup): change the bindings in the next turn
      setTimeout(() => {
        this.gaia = isGaia(t?.name);
        this.chipColors = chipColors(t?.name);
        // the colours of the axes follow the theme
        this.chart?.destroy();
        this.chart = undefined;
        setTimeout(() => this.draw());
      });
    });
  }

  ngAfterViewInit(): void {
    this.sub = timer(0, POLL_MS).subscribe(() => this.poll());
  }

  ngOnDestroy(): void {
    this.sub?.unsubscribe();
    this.themeSub?.unsubscribe();
    this.chart?.destroy();
  }

  setRange(hours: number): void {
    if (hours === this.rangeHours) return;
    this.rangeHours = hours;
    localStorage.setItem('insightsRangeHours', String(hours));
    // load the new range from its start
    this.points = [];
    this.last = 0;
    this.poll();
  }

  // ---------------------------------------------------------------------------
  // data: the history samples of the range, then every 5 s the new ones (as
  // the dashboard's hashrate chart)

  private get spanMs(): number {
    return this.rangeHours * 3600000;
  }

  private async poll(): Promise<void> {
    if (this.busy) return;
    this.busy = true;
    try {
      const now = Date.now();
      let start = this.last ? this.last + 1 : now - this.spanMs;
      for (let page = 0; page < MAX_PAGES; page++) {
        const info = await this.http
          .get<IInsights>('/api/v2/insights', {
            params: {
              ts: String(start),
              cur: String(Date.now()),
              historySpan: String(Math.max(1000, now - start + POLL_MS)),
              limit: String(PAGE),
            },
          })
          .toPromise();
        if (!info) break;
        this.info = info;
        this.error = false;
        const h = info.history;
        if (!h) break;
        this.add(h.timestampBase, h.timestamps, h.bestDiff, h.bestChip);
        if (!h.hasMore || !h.timestamps.length) break;
        start = this.last + 1;
      }
      // keep the range
      const from = Date.now() - this.spanMs;
      const drop = this.points.findIndex(p => p.t >= from);
      if (drop > 0) this.points.splice(0, drop);
      else if (drop < 0) this.points = [];
      this.draw();
    } catch {
      this.error = true;
    } finally {
      this.busy = false;
    }
  }

  private add(base: number, ts: number[], best: number[], chip: number[]): void {
    for (let i = 0; i < ts.length; i++) {
      const t = base + ts[i];
      if (t <= this.last) continue;
      this.last = t;
      // a sample without a nonce
      if (!(best[i] > 0)) continue;
      this.points.push({ t, diff: best[i], chip: chip[i] });
    }
  }

  // ---------------------------------------------------------------------------
  // values for the template

  get activePool(): IInsightsPool | undefined {
    return this.info?.pools.find(p => p.active) ?? this.info?.pools[0];
  }

  get efficiency(): number {
    const ths = (this.info?.hashRate ?? 0) / 1000;
    return ths > 0 ? (this.info?.power.watts ?? 0) / ths : 0;
  }

  get bestPoint(): number {
    return this.points.reduce((m, p) => Math.max(m, p.diff), 0);
  }

  get pointCount(): number {
    return this.points.length;
  }

  get hasChipTemps(): boolean {
    return (this.info?.chips ?? []).some(c => c.temp > 0);
  }

  get domainCount(): number {
    return this.info?.chips[0]?.domains.length ?? 0;
  }

  /** The chip's errors in percent of its total (valid + error) hashrate. */
  errorPercent(c: IInsightsChip): number {
    const total = c.hashRate + c.errorHashRate;
    return total > 0 ? (c.errorHashRate / total) * 100 : 0;
  }

  /** Deviation of a chip from the average chip, in percent. */
  chipDeviation(c: IInsightsChip): number {
    const chips = this.info?.chips ?? [];
    const avg = chips.reduce((s, x) => s + x.hashRate, 0) / (chips.length || 1);
    return avg > 0 ? (c.hashRate / avg - 1) * 100 : 0;
  }

  /** A domain's share of its chip's average domain (1 = average). */
  domainRatio(c: IInsightsChip, v: number): number {
    const avg = c.domains.reduce((s, x) => s + x, 0) / (c.domains.length || 1);
    return avg > 0 ? v / avg : 0;
  }

  domainHeight(c: IInsightsChip, v: number): number {
    return Math.max(4, Math.min(100, this.domainRatio(c, v) * 70));
  }

  domainClass(c: IInsightsChip, v: number): string {
    const r = this.domainRatio(c, v);
    return r < 0.5 ? 'bad' : r < 0.8 ? 'weak' : 'ok';
  }

  // ---------------------------------------------------------------------------
  // scatter plot

  private draw(): void {
    const canvas = this.scatterRef?.nativeElement;
    if (!canvas || !this.info) return;
    const t = (k: string) => this.translate.instant(k);
    const fg = getComputedStyle(canvas).color || '#999';
    const grid = 'rgba(128,128,128,0.15)';

    const chips = this.info.chips.length || 1;
    const byChip: { x: number; y: number }[][] = Array.from({ length: chips }, () => []);
    for (const p of this.points) {
      (byChip[p.chip] ?? byChip[0]).push({ x: p.t, y: p.diff });
    }

    const x1 = Date.now();
    const x0 = x1 - this.spanMs;
    const line = (y: number) => [{ x: x0, y }, { x: x1, y }];
    // round minutes between the time ticks, at most about 8 of them
    const step = [1, 2, 5, 10, 15, 30, 60, 120, 180, 360, 720]
      .map(m => m * 60000)
      .find(ms => (x1 - x0) / ms <= 8) ?? 720 * 60000;

    const datasets: any[] = byChip.map((data, i) => ({
      type: 'scatter',
      key: `chip${i}`,
      label: `${t('INSIGHTS.CHIP')} ${i}`,
      data,
      pointRadius: this.rangeHours > 6 ? 1.5 : 2.5,
      pointHoverRadius: 5,
      backgroundColor: this.chipColors[i % this.chipColors.length],
      borderWidth: 0,
    }));
    const pool = this.activePool;
    if (pool && pool.poolDifficulty > 0 && pool.poolDifficulty < 4294967295) {
      datasets.push({
        type: 'line',
        key: 'pool',
        label: t('INSIGHTS.POOL_DIFF'),
        data: line(pool.poolDifficulty),
        borderColor: '#6b7280',
        backgroundColor: '#6b7280',
        borderWidth: 1.5,
        pointRadius: 0,
      });
    }
    if (pool && pool.networkDifficulty > 0) {
      datasets.push({
        type: 'line',
        key: 'network',
        label: t('INSIGHTS.NETWORK_DIFF'),
        data: line(pool.networkDifficulty),
        borderColor: '#ef4444',
        backgroundColor: '#ef4444',
        borderWidth: 1.5,
        pointRadius: 0,
        // far above the points: it would squeeze them; a click on the
        // legend shows it
        hidden: true,
      });
    }
    // the best nonce of the range as a diamond in its chip's colour: when
    // and on which chip it was found (idea from #248)
    const best = this.points.reduce<Point | undefined>((b, p) => (!b || p.diff > b.diff ? p : b), undefined);
    if (best) {
      datasets.push({
        type: 'scatter',
        key: 'best',
        label: t('INSIGHTS.BEST'),
        chip: best.chip,
        data: [{ x: best.t, y: best.diff }],
        pointStyle: 'rectRot',
        pointRadius: 7,
        pointHoverRadius: 9,
        backgroundColor: this.chipColors[best.chip % this.chipColors.length],
        borderColor: fg,
        borderWidth: 1.5,
      });
    }

    // the legend toggles the user made, else each dataset's default
    datasets.forEach(d => (d.hidden = this.hidden[d.key] ?? d.hidden ?? false));

    if (this.chart) {
      this.chart.data.datasets = datasets;
      this.chart.options.scales!['x']!.min = x0;
      this.chart.options.scales!['x']!.max = x1;
      (this.chart.options.scales!['x']!.ticks as any).stepSize = step;
      this.chart.update('none');
      return;
    }

    const time = (v: number) =>
      new Date(v).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    this.chart = new Chart(canvas, {
      type: 'scatter',
      data: { datasets },
      options: {
        animation: false,
        maintainAspectRatio: false,
        parsing: false,
        scales: {
          x: {
            type: 'linear',
            min: x0,
            max: x1,
            ticks: { color: fg, stepSize: step, callback: v => time(Number(v)) } as any,
            // ticks on whole minutes (in local time) of the current step
            afterBuildTicks: (axis: any) => {
              const st = (axis.options.ticks as any).stepSize as number;
              const tz = new Date().getTimezoneOffset() * 60000;
              const ticks = [];
              for (let v = Math.ceil((axis.min - tz) / st) * st + tz; v <= axis.max; v += st) {
                ticks.push({ value: v });
              }
              axis.ticks = ticks;
            },
            grid: { color: grid },
          },
          y: {
            type: 'logarithmic',
            ticks: {
              color: fg,
              // only 1, 2 and 5 of each decade
              callback: v => {
                const n = Number(v);
                const m = n / Math.pow(10, Math.floor(Math.log10(n)));
                return [1, 2, 5].some(k => Math.abs(m - k) < 1e-6) ? HumanReadablePipe.transform(n) : '';
              },
            },
            grid: { color: grid },
            title: { display: true, text: t('INSIGHTS.DIFFICULTY'), color: fg },
          },
        },
        plugins: {
          legend: {
            position: 'bottom',
            labels: { color: fg, boxWidth: 10, usePointStyle: true },
            // toggle and remember it (localStorage), as the dashboard chart does
            onClick: (_e: any, item: any, legend: any) => {
              const chart = legend.chart;
              const i = item.datasetIndex;
              const hide = chart.isDatasetVisible(i);
              if (hide) chart.hide(i);
              else chart.show(i);
              this.hidden[chart.data.datasets[i].key] = hide;
              localStorage.setItem(HIDDEN_KEY, JSON.stringify(this.hidden));
            },
          },
          tooltip: {
            callbacks: {
              label: (ctx: any) => {
                const chip = ctx.dataset.chip !== undefined ? `${t('INSIGHTS.CHIP')} ${ctx.dataset.chip}, ` : '';
                return `${ctx.dataset.label}: ${HumanReadablePipe.transform(ctx.parsed.y)} (${chip}${time(ctx.parsed.x)})`;
              },
            },
          },
        },
      } as any,
    });
  }
}
