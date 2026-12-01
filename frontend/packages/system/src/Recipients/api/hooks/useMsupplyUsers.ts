import { useGql, useQuery } from '@notify-frontend/common';
import { getSdk } from '../operations.generated';
import { MSUPPLY_USERS } from '../../../cacheKeys';

// Active mSupply users, read from the mSupply datasource
export const useMsupplyUsers = () => {
  const { client } = useGql();
  const sdk = getSdk(client);

  return useQuery([MSUPPLY_USERS], async () => {
    const response = await sdk.MsupplyUsers();
    return response?.msupplyUsers ?? [];
  });
};
