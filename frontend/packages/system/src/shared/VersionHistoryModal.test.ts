import { changes, flatten } from './VersionHistoryModal';

describe('version history', () => {
  it('flattens a saved copy into readable fields', () => {
    expect(
      flatten({
        title: 'Stock',
        configuration_data: { bodyTemplate: 'Hi', recipientIds: ['a', 'b'] },
      })
    ).toEqual({
      Title: 'Stock',
      'Body template': 'Hi',
      'Recipient ids': 'a, b',
    });
  });

  it('lists only what differs', () => {
    const v1 = JSON.stringify({ query: 'SELECT 1', name: 'Stock' });
    const v2 = JSON.stringify({ query: 'SELECT 2', name: 'Stock' });
    expect(changes(v1, v2)).toEqual([
      { field: 'Query', before: 'SELECT 1', after: 'SELECT 2' },
    ]);
    expect(changes(v1, v1)).toEqual([]);
  });
});
