import { applicableFilters, lookbackStart, usesKey } from './ReportFilters';
import { FilterTypeNode } from '@notify-frontend/common';

// A list filter whose options query uses the parent's key, if any
const filter = (id: string, key: string, parentKey: string | null = null) => ({
  __typename: 'NotificationFilterNode' as const,
  id,
  name: id,
  key,
  filterType: FilterTypeNode.List,
  optionsQuery: parentKey
    ? `SELECT id FROM t WHERE p IN ({{ ${parentKey} }})`
    : 'SELECT id FROM t',
  multiSelect: true,
  includeAll: true,
});

describe('usesKey', () => {
  it('matches the key as the server does', () => {
    expect(usesKey('WHERE id IN ({{ store_ids }})', 'store_ids')).toBe(true);
    expect(usesKey('WHERE id IN ({{store_ids}})', 'store_ids')).toBe(true);
    expect(
      usesKey('BETWEEN {{ period_from }} AND {{ period_to }}', 'period')
    ).toBe(true);
    expect(usesKey('WHERE id IN ({{ store_ids_old }})', 'store_ids')).toBe(
      false
    );
    expect(usesKey("WHERE id = 'store_ids'", 'store_ids')).toBe(false);
  });
});

describe('applicableFilters', () => {
  const all = [
    filter('store', 'store_ids', 'district_ids'),
    filter('province', 'province_ids'),
    filter('district', 'district_ids', 'province_ids'),
    filter('item', 'item_ids'),
  ];

  it('includes parents and orders them first', () => {
    const used = applicableFilters(
      all,
      ['SELECT 1 WHERE s IN ({{ store_ids }})'],
      null
    );
    expect(used.map(f => f.id)).toEqual(['province', 'district', 'store']);
  });

  it('includes the split filter even if no query uses it', () => {
    const used = applicableFilters(all, ['SELECT 1'], 'item');
    expect(used.map(f => f.id)).toEqual(['item']);
  });
});

describe('lookbackStart', () => {
  it('counts back from the end date', () => {
    const to = new Date(2026, 11, 1, 8, 0);
    expect(lookbackStart('1w', to)).toEqual(new Date(2026, 10, 24, 8, 0));
    expect(lookbackStart('3M', to)).toEqual(new Date(2026, 8, 1, 8, 0));
  });
});
