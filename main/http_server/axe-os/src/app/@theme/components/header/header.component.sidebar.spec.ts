import { DEFAULT_MEDIA_BREAKPOINTS, NbMediaBreakpointsService } from '@nebular/theme';
import { HeaderComponent } from './header.component';

/**
 * The sidebar after loading the page. Only the sidebar helpers are exercised,
 * so the component is created without DI.
 */
describe('HeaderComponent: sidebar after loading', () => {
  let stored: string | null;

  /** What the header does with the sidebar in a window of this width. */
  const load = (width: number): string[] => {
    const done: string[] = [];
    const c = Object.create(HeaderComponent.prototype) as HeaderComponent;
    const any = c as any;
    any.breakpointService = new NbMediaBreakpointsService(DEFAULT_MEDIA_BREAKPOINTS);
    any.sidebarService = {
      expand: () => done.push('expand'),
      compact: () => done.push('compact'),
      collapse: () => done.push('collapse'),
    };
    (Object.getOwnPropertyDescriptor(window, 'innerWidth')!.get as jasmine.Spy).and.returnValue(width);
    any.loadSidebarStateFromLocalStorage();
    c.ngAfterViewInit();
    return done;
  };

  beforeEach(() => {
    stored = localStorage.getItem('sidebarState');
    localStorage.removeItem('sidebarState');
    spyOnProperty(window, 'innerWidth');
  });

  afterEach(() => {
    if (stored === null) localStorage.removeItem('sidebarState');
    else localStorage.setItem('sidebarState', stored);
  });

  it('is open only where it does not cover the page', () => {
    const states = [700, 767, 768, 1000, 1199, 1200, 1280].map(w => [w, ...load(w)]);
    expect(states).toEqual([
      [700, 'collapse'], [767, 'collapse'],
      [768, 'compact'], [1000, 'compact'], [1199, 'compact'],
      [1200, 'expand'], [1280, 'expand'],
    ]);
  });

  it('keeps the state the user chose, at every width', () => {
    localStorage.setItem('sidebarState', 'expanded');
    expect([700, 1000, 1280].map(w => load(w)[0])).toEqual(['expand', 'expand', 'expand']);
    localStorage.setItem('sidebarState', 'collapsed');
    expect([700, 1000, 1280].map(w => load(w)[0])).toEqual(['collapse', 'collapse', 'collapse']);
  });
});
