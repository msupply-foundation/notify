import * as Types from '@notify-frontend/common';

import { GraphQLClient } from 'graphql-request';
import * as Dom from 'graphql-request/dist/types.dom';
import gql from 'graphql-tag';
export type NotificationQueryRowFragment = { __typename: 'NotificationQueryNode', id: string, name: string, referenceName: string, description: string, query: string, requiredParameters: Array<string> };

export type NotificationQueriesQueryVariables = Types.Exact<{
  filter?: Types.InputMaybe<Types.RecipientListFilterInput>;
  page?: Types.InputMaybe<Types.PaginationInput>;
  sort?: Types.InputMaybe<Array<Types.RecipientListSortInput> | Types.RecipientListSortInput>;
}>;


export type NotificationQueriesQuery = { __typename: 'FullQuery', notificationQueries: { __typename: 'NotificationQueryConnector', totalCount: number, nodes: Array<{ __typename: 'NotificationQueryNode', id: string, name: string, referenceName: string, description: string, query: string, requiredParameters: Array<string> }> } };

export type CreateNotificationQueryMutationVariables = Types.Exact<{
  input: Types.CreateNotificationQueryInput;
}>;


export type CreateNotificationQueryMutation = { __typename: 'FullMutation', createNotificationQuery: { __typename: 'NotificationQueryNode', id: string, name: string, referenceName: string, description: string, query: string, requiredParameters: Array<string> } };

export type UpdateNotificationQueryMutationVariables = Types.Exact<{
  input: Types.UpdateNotificationQueryInput;
}>;


export type UpdateNotificationQueryMutation = { __typename: 'FullMutation', updateNotificationQuery: { __typename: 'NotificationQueryNode', id: string, name: string, referenceName: string, description: string, query: string, requiredParameters: Array<string> } };

export type DeleteNotificationQueryMutationVariables = Types.Exact<{
  id: Types.Scalars['String']['input'];
}>;


export type DeleteNotificationQueryMutation = { __typename: 'FullMutation', deleteNotificationQuery: { __typename: 'DeleteResponse', id: string } };

export type TestNotificationQueryQueryVariables = Types.Exact<{
  sqlQuery?: Types.InputMaybe<Types.Scalars['String']['input']>;
  params?: Types.InputMaybe<Types.Scalars['String']['input']>;
}>;


export type TestNotificationQueryQuery = { __typename: 'FullQuery', runSqlQueryWithParameters: { __typename: 'NodeError' } | { __typename: 'QueryResultNode', queryError?: string | null, query: string, results: string } };

export type NotificationFilterRowFragment = { __typename: 'NotificationFilterNode', id: string, name: string, key: string, filterType: Types.FilterTypeNode, optionsQuery: string, multiSelect: boolean, parentFilterId?: string | null, includeAll: boolean };

export type NotificationFiltersQueryVariables = Types.Exact<{ [key: string]: never; }>;


export type NotificationFiltersQuery = { __typename: 'FullQuery', notificationFilters: Array<{ __typename: 'NotificationFilterNode', id: string, name: string, key: string, filterType: Types.FilterTypeNode, optionsQuery: string, multiSelect: boolean, parentFilterId?: string | null, includeAll: boolean }> };

export type NotificationFilterOptionsQueryVariables = Types.Exact<{
  filterId: Types.Scalars['String']['input'];
  selections?: Types.InputMaybe<Array<Types.FilterSelectionInput> | Types.FilterSelectionInput>;
}>;


export type NotificationFilterOptionsQuery = { __typename: 'FullQuery', notificationFilterOptions: Array<{ __typename: 'FilterOptionNode', value: string, label: string }> };

export type UpsertNotificationFilterMutationVariables = Types.Exact<{
  input: Types.UpsertNotificationFilterInput;
}>;


export type UpsertNotificationFilterMutation = { __typename: 'FullMutation', upsertNotificationFilter: { __typename: 'NotificationFilterNode', id: string, name: string, key: string, filterType: Types.FilterTypeNode, optionsQuery: string, multiSelect: boolean, parentFilterId?: string | null, includeAll: boolean } };

export type DeleteNotificationFilterMutationVariables = Types.Exact<{
  id: Types.Scalars['String']['input'];
}>;


export type DeleteNotificationFilterMutation = { __typename: 'FullMutation', deleteNotificationFilter: string };

export type NotificationFilterTestValuesQueryVariables = Types.Exact<{
  sql: Types.Scalars['String']['input'];
  selections?: Types.InputMaybe<Array<Types.FilterSelectionInput> | Types.FilterSelectionInput>;
}>;


export type NotificationFilterTestValuesQuery = { __typename: 'FullQuery', notificationFilterTestValues: string };

export type NotificationFilterOptionsPreviewQueryVariables = Types.Exact<{
  optionsQuery: Types.Scalars['String']['input'];
  parentFilterId?: Types.InputMaybe<Types.Scalars['String']['input']>;
}>;


export type NotificationFilterOptionsPreviewQuery = { __typename: 'FullQuery', notificationFilterOptionsPreview: Array<{ __typename: 'FilterOptionNode', value: string, label: string }> };

export type ReorderNotificationFiltersMutationVariables = Types.Exact<{
  ids: Array<Types.Scalars['String']['input']> | Types.Scalars['String']['input'];
}>;


export type ReorderNotificationFiltersMutation = { __typename: 'FullMutation', reorderNotificationFilters: boolean };

export type QueryVersionsQueryVariables = Types.Exact<{
  id: Types.Scalars['String']['input'];
}>;


export type QueryVersionsQuery = { __typename: 'FullQuery', queryVersions: Array<{ __typename: 'VersionNode', id: string, version: number, createdAt: string, note: string, data: string, userName?: string | null }> };

export type RestoreQueryVersionMutationVariables = Types.Exact<{
  versionId: Types.Scalars['String']['input'];
}>;


export type RestoreQueryVersionMutation = { __typename: 'FullMutation', restoreQueryVersion: { __typename: 'NotificationQueryNode', id: string, name: string, referenceName: string, description: string, query: string, requiredParameters: Array<string> } };

export const NotificationQueryRowFragmentDoc = gql`
    fragment NotificationQueryRow on NotificationQueryNode {
  id
  name
  referenceName
  description
  query
  requiredParameters
}
    `;
export const NotificationFilterRowFragmentDoc = gql`
    fragment NotificationFilterRow on NotificationFilterNode {
  id
  name
  key
  filterType
  optionsQuery
  multiSelect
  parentFilterId
  includeAll
}
    `;
export const NotificationQueriesDocument = gql`
    query notificationQueries($filter: RecipientListFilterInput, $page: PaginationInput, $sort: [RecipientListSortInput!]) {
  notificationQueries(filter: $filter, page: $page, sort: $sort) {
    ... on NotificationQueryConnector {
      totalCount
      nodes {
        ...NotificationQueryRow
      }
    }
  }
}
    ${NotificationQueryRowFragmentDoc}`;
export const CreateNotificationQueryDocument = gql`
    mutation createNotificationQuery($input: CreateNotificationQueryInput!) {
  createNotificationQuery(input: $input) {
    ... on NotificationQueryNode {
      ...NotificationQueryRow
    }
  }
}
    ${NotificationQueryRowFragmentDoc}`;
export const UpdateNotificationQueryDocument = gql`
    mutation updateNotificationQuery($input: UpdateNotificationQueryInput!) {
  updateNotificationQuery(input: $input) {
    ... on NotificationQueryNode {
      ...NotificationQueryRow
    }
  }
}
    ${NotificationQueryRowFragmentDoc}`;
export const DeleteNotificationQueryDocument = gql`
    mutation deleteNotificationQuery($id: String!) {
  deleteNotificationQuery(id: $id) {
    ... on DeleteResponse {
      id
    }
  }
}
    `;
export const TestNotificationQueryDocument = gql`
    query testNotificationQuery($sqlQuery: String, $params: String) {
  runSqlQueryWithParameters(sqlQuery: $sqlQuery, parameters: $params) {
    ... on QueryResultNode {
      queryError
      query
      results
    }
  }
}
    `;
export const NotificationFiltersDocument = gql`
    query NotificationFilters {
  notificationFilters {
    ...NotificationFilterRow
  }
}
    ${NotificationFilterRowFragmentDoc}`;
export const NotificationFilterOptionsDocument = gql`
    query NotificationFilterOptions($filterId: String!, $selections: [FilterSelectionInput!]) {
  notificationFilterOptions(filterId: $filterId, selections: $selections) {
    value
    label
  }
}
    `;
export const UpsertNotificationFilterDocument = gql`
    mutation UpsertNotificationFilter($input: UpsertNotificationFilterInput!) {
  upsertNotificationFilter(input: $input) {
    ...NotificationFilterRow
  }
}
    ${NotificationFilterRowFragmentDoc}`;
export const DeleteNotificationFilterDocument = gql`
    mutation DeleteNotificationFilter($id: String!) {
  deleteNotificationFilter(id: $id)
}
    `;
export const NotificationFilterTestValuesDocument = gql`
    query NotificationFilterTestValues($sql: String!, $selections: [FilterSelectionInput!]) {
  notificationFilterTestValues(sql: $sql, selections: $selections)
}
    `;
export const NotificationFilterOptionsPreviewDocument = gql`
    query NotificationFilterOptionsPreview($optionsQuery: String!, $parentFilterId: String) {
  notificationFilterOptionsPreview(
    optionsQuery: $optionsQuery
    parentFilterId: $parentFilterId
  ) {
    value
    label
  }
}
    `;
export const ReorderNotificationFiltersDocument = gql`
    mutation ReorderNotificationFilters($ids: [String!]!) {
  reorderNotificationFilters(ids: $ids)
}
    `;
export const QueryVersionsDocument = gql`
    query queryVersions($id: String!) {
  queryVersions(id: $id) {
    id
    version
    createdAt
    note
    data
    userName
  }
}
    `;
export const RestoreQueryVersionDocument = gql`
    mutation restoreQueryVersion($versionId: String!) {
  restoreQueryVersion(versionId: $versionId) {
    ... on NotificationQueryNode {
      ...NotificationQueryRow
    }
  }
}
    ${NotificationQueryRowFragmentDoc}`;

export type SdkFunctionWrapper = <T>(action: (requestHeaders?:Record<string, string>) => Promise<T>, operationName: string, operationType?: string) => Promise<T>;


const defaultWrapper: SdkFunctionWrapper = (action, _operationName, _operationType) => action();

export function getSdk(client: GraphQLClient, withWrapper: SdkFunctionWrapper = defaultWrapper) {
  return {
    notificationQueries(variables?: NotificationQueriesQueryVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<NotificationQueriesQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<NotificationQueriesQuery>(NotificationQueriesDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'notificationQueries', 'query');
    },
    createNotificationQuery(variables: CreateNotificationQueryMutationVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<CreateNotificationQueryMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CreateNotificationQueryMutation>(CreateNotificationQueryDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'createNotificationQuery', 'mutation');
    },
    updateNotificationQuery(variables: UpdateNotificationQueryMutationVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<UpdateNotificationQueryMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<UpdateNotificationQueryMutation>(UpdateNotificationQueryDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'updateNotificationQuery', 'mutation');
    },
    deleteNotificationQuery(variables: DeleteNotificationQueryMutationVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<DeleteNotificationQueryMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<DeleteNotificationQueryMutation>(DeleteNotificationQueryDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'deleteNotificationQuery', 'mutation');
    },
    testNotificationQuery(variables?: TestNotificationQueryQueryVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<TestNotificationQueryQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<TestNotificationQueryQuery>(TestNotificationQueryDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'testNotificationQuery', 'query');
    },
    NotificationFilters(variables?: NotificationFiltersQueryVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<NotificationFiltersQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<NotificationFiltersQuery>(NotificationFiltersDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'NotificationFilters', 'query');
    },
    NotificationFilterOptions(variables: NotificationFilterOptionsQueryVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<NotificationFilterOptionsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<NotificationFilterOptionsQuery>(NotificationFilterOptionsDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'NotificationFilterOptions', 'query');
    },
    UpsertNotificationFilter(variables: UpsertNotificationFilterMutationVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<UpsertNotificationFilterMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<UpsertNotificationFilterMutation>(UpsertNotificationFilterDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'UpsertNotificationFilter', 'mutation');
    },
    DeleteNotificationFilter(variables: DeleteNotificationFilterMutationVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<DeleteNotificationFilterMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<DeleteNotificationFilterMutation>(DeleteNotificationFilterDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'DeleteNotificationFilter', 'mutation');
    },
    NotificationFilterTestValues(variables: NotificationFilterTestValuesQueryVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<NotificationFilterTestValuesQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<NotificationFilterTestValuesQuery>(NotificationFilterTestValuesDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'NotificationFilterTestValues', 'query');
    },
    NotificationFilterOptionsPreview(variables: NotificationFilterOptionsPreviewQueryVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<NotificationFilterOptionsPreviewQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<NotificationFilterOptionsPreviewQuery>(NotificationFilterOptionsPreviewDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'NotificationFilterOptionsPreview', 'query');
    },
    ReorderNotificationFilters(variables: ReorderNotificationFiltersMutationVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<ReorderNotificationFiltersMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<ReorderNotificationFiltersMutation>(ReorderNotificationFiltersDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'ReorderNotificationFilters', 'mutation');
    },
    queryVersions(variables: QueryVersionsQueryVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<QueryVersionsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<QueryVersionsQuery>(QueryVersionsDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'queryVersions', 'query');
    },
    restoreQueryVersion(variables: RestoreQueryVersionMutationVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<RestoreQueryVersionMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<RestoreQueryVersionMutation>(RestoreQueryVersionDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'restoreQueryVersion', 'mutation');
    }
  };
}
export type Sdk = ReturnType<typeof getSdk>;