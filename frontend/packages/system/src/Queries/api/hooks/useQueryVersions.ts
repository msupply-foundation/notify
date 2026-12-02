import {
  useGql,
  useMutation,
  useQuery,
  useQueryClient,
} from '@notify-frontend/common';
import { getSdk } from '../operations.generated';
import { NOTIFICATION_QUERIES, VERSIONS } from '../../../cacheKeys';

// Saved versions of a query, newest first
export const useQueryVersions = (id: string, enabled: boolean) => {
  const { client } = useGql();
  const sdk = getSdk(client);
  return useQuery(
    [VERSIONS, 'query', id],
    async () => (await sdk.queryVersions({ id })).queryVersions,
    { enabled }
  );
};

export const useRestoreQueryVersion = () => {
  const { client } = useGql();
  const sdk = getSdk(client);
  const queryClient = useQueryClient();
  return useMutation(sdk.restoreQueryVersion, {
    onSettled: () => {
      queryClient.invalidateQueries(NOTIFICATION_QUERIES);
      queryClient.invalidateQueries(VERSIONS);
    },
  });
};
