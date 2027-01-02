import { ElementRef } from '@angular/core';
import { fakeAsync, tick } from '@angular/core/testing';
import { Subject } from 'rxjs';
import { InsightsComponent } from './insights.component';

describe('InsightsComponent: chip colours and theme', () => {
  const create = (currentTheme: string, change = new Subject<{ name: string }>()) =>
    new InsightsComponent(
      {} as any,
      { instant: (k: string) => k } as any,
      { currentTheme, onThemeChange: () => change } as any,
    );

  /** Contrast of a colour on white (WCAG 2). */
  const onWhite = (hex: string): number => {
    const [r, g, b] = [1, 3, 5]
      .map(i => parseInt(hex.slice(i, i + 2), 16) / 255)
      .map(v => (v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)));
    return 1.05 / (0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05);
  };

  it('can be seen on the white of the Light theme, in the chart too', () => {
    const c = create('default');
    expect(new Set(c.chipColors).size).toBe(12);
    c.chipColors.forEach(color => expect(onWhite(color)).withContext(color).toBeGreaterThanOrEqual(3));

    c.scatterRef = new ElementRef(document.createElement('canvas'));
    c.info = { chips: Array.from({ length: 12 }, () => ({})), pools: [] } as any;
    (c as any).points = [{ t: Date.now(), diff: 1000, chip: 5 }];
    (c as any).draw();
    const datasets: any[] = (c as any).chart.data.datasets;
    expect(datasets.filter(d => /^chip/.test(d.key)).map(d => d.backgroundColor)).toEqual(c.chipColors);
    expect(datasets.find(d => d.key === 'best').backgroundColor).toBe(c.chipColors[5]);
    c.ngOnDestroy();
  });

  it('changes with the theme, and only for the Light one', fakeAsync(() => {
    const change = new Subject<{ name: string }>();
    const c = create('cosmic', change);
    const dark = c.chipColors;
    const colours = ['default', 'dark', 'gaia', 'gaia-dark', 'cosmic'].map(name => {
      change.next({ name });
      tick();
      return c.chipColors;
    });
    expect(colours[0]).not.toEqual(dark);
    colours.slice(1).forEach(x => expect(x).toEqual(dark));
    c.ngOnDestroy();
  }));
});
