import * as Types from '@notify-frontend/common';

import { GraphQLClient } from 'graphql-request';
import * as Dom from 'graphql-request/dist/types.dom';
import gql from 'graphql-tag';
export type NotificationConfigRowFragment = { __typename: 'NotificationConfigNode', id: string, title: string, kind: Types.ConfigKind, configurationData: string, status: Types.ConfigStatus, parameters: string, parameterQueryId?: string | null, recipientIds: Array<string>, recipientListIds: Array<string>, sqlRecipientListIds: Array<string>, msupplyUserIds: Array<string>, nextDueDatetime?: string | null, lastRunDatetime?: string | null, lastFailure?: { __typename: 'LastFailureNode', failedAt: string, reason: string } | null };

export type NotificationConfigsQueryVariables = Types.Exact<{
  filter?: Types.InputMaybe<Types.NotificationConfigFilterInput>;
  page?: Types.InputMaybe<Types.PaginationInput>;
  sort?: Types.InputMaybe<Array<Types.NotificationConfigSortInput> | Types.NotificationConfigSortInput>;
}>;


export type NotificationConfigsQuery = { __typename: 'FullQuery', notificationConfigs: { __typename: 'NotificationConfigConnector', totalCount: number, nodes: Array<{ __typename: 'NotificationConfigNode', id: string, title: string, kind: Types.ConfigKind, configurationData: string, status: Types.ConfigStatus, parameters: string, parameterQueryId?: string | null, recipientIds: Array<string>, recipientListIds: Array<string>, sqlRecipientListIds: Array<string>, msupplyUserIds: Array<string>, nextDueDatetime?: string | null, lastRunDatetime?: string | null, lastFailure?: { __typename: 'LastFailureNode', failedAt: string, reason: string } | null }> } };

export type CreateNotificationConfigMutationVariables = Types.Exact<{
  input: Types.CreateNotificationConfigInput;
}>;


export type CreateNotificationConfigMutation = { __typename: 'FullMutation', createNotificationConfig: { __typename: 'NotificationConfigNode', id: string, title: string, kind: Types.ConfigKind, configurationData: string, status: Types.ConfigStatus, parameters: string, parameterQueryId?: string | null, recipientIds: Array<string>, recipientListIds: Array<string>, sqlRecipientListIds: Array<string>, msupplyUserIds: Array<string>, nextDueDatetime?: string | null, lastRunDatetime?: string | null, lastFailure?: { __typename: 'LastFailureNode', failedAt: string, reason: string } | null } };

export type UpdateNotificationConfigMutationVariables = Types.Exact<{
  input: Types.UpdateNotificationConfigInput;
}>;


export type UpdateNotificationConfigMutation = { __typename: 'FullMutation', updateNotificationConfig: { __typename: 'NotificationConfigNode', id: string, title: string, kind: Types.ConfigKind, configurationData: string, status: Types.ConfigStatus, parameters: string, parameterQueryId?: string | null, recipientIds: Array<string>, recipientListIds: Array<string>, sqlRecipientListIds: Array<string>, msupplyUserIds: Array<string>, nextDueDatetime?: string | null, lastRunDatetime?: string | null, lastFailure?: { __typename: 'LastFailureNode', failedAt: string, reason: string } | null } };

export type DeleteNotificationConfigMutationVariables = Types.Exact<{
  id: Types.Scalars['String']['input'];
}>;


export type DeleteNotificationConfigMutation = { __typename: 'FullMutation', deleteNotificationConfig: { __typename: 'DeleteResponse', id: string } };

export type DuplicateNotificationConfigMutationVariables = Types.Exact<{
  input: Types.DuplicateNotificationConfigInput;
}>;


export type DuplicateNotificationConfigMutation = { __typename: 'FullMutation', duplicateNotificationConfig: { __typename: 'NotificationConfigNode', id: string, title: string, kind: Types.ConfigKind, configurationData: string, status: Types.ConfigStatus, parameters: string, parameterQueryId?: string | null, recipientIds: Array<string>, recipientListIds: Array<string>, sqlRecipientListIds: Array<string>, msupplyUserIds: Array<string>, nextDueDatetime?: string | null, lastRunDatetime?: string | null, lastFailure?: { __typename: 'LastFailureNode', failedAt: string, reason: string } | null } };

export type RunSqlQueryWithParametersQueryVariables = Types.Exact<{
  sqlQuery?: Types.InputMaybe<Types.Scalars['String']['input']>;
  params?: Types.InputMaybe<Types.Scalars['String']['input']>;
}>;


export type RunSqlQueryWithParametersQuery = { __typename: 'FullQuery', runSqlQueryWithParameters: { __typename: 'NodeError' } | { __typename: 'QueryResultNode', queryError?: string | null, query: string, results: string } };

export type PreviewScheduledNotificationQueryVariables = Types.Exact<{
  draft: Types.ScheduledNotificationDraftInput;
}>;


export type PreviewScheduledNotificationQuery = { __typename: 'FullQuery', previewScheduledNotification: { __typename: 'ScheduledNotificationPreviewNode', attachmentFileName?: string | null, attachmentBase64?: string | null, error?: string | null, messages: Array<{ __typename: 'PreviewMessageNode', subject: string, body: string, recipients: Array<{ __typename: 'PreviewRecipientNode', name: string, toAddress: string }> }>, tables: Array<{ __typename: 'PreviewTableNode', name: string, title: string, filters: Array<string>, rows: string }> } };

export type SendTestScheduledNotificationMutationVariables = Types.Exact<{
  draft: Types.ScheduledNotificationDraftInput;
}>;


export type SendTestScheduledNotificationMutation = { __typename: 'FullMutation', sendTestScheduledNotification: { __typename: 'TestSendNode', sentTo: string, emailCount: number } };

export type ReportVersionsQueryVariables = Types.Exact<{
  id: Types.Scalars['String']['input'];
}>;


export type ReportVersionsQuery = { __typename: 'FullQuery', reportVersions: Array<{ __typename: 'VersionNode', id: string, version: number, createdAt: string, note: string, data: string, userName?: string | null }> };

export type VersionRowFragment = { __typename: 'VersionNode', id: string, version: number, createdAt: string, note: string, data: string, userName?: string | null };

export type RestoreReportVersionMutationVariables = Types.Exact<{
  versionId: Types.Scalars['String']['input'];
}>;


export type RestoreReportVersionMutation = { __typename: 'FullMutation', restoreReportVersion: { __typename: 'NotificationConfigNode', id: string, title: string, kind: Types.ConfigKind, configurationData: string, status: Types.ConfigStatus, parameters: string, parameterQueryId?: string | null, recipientIds: Array<string>, recipientListIds: Array<string>, sqlRecipientListIds: Array<string>, msupplyUserIds: Array<string>, nextDueDatetime?: string | null, lastRunDatetime?: string | null, lastFailure?: { __typename: 'LastFailureNode', failedAt: string, reason: string } | null } };

export const NotificationConfigRowFragmentDoc = gql`
    fragment NotificationConfigRow on NotificationConfigNode {
  id
  title
  kind
  configurationData
  status
  parameters
  parameterQueryId
  recipientIds
  recipientListIds
  sqlRecipientListIds
  lastFailure {
    failedAt
    reason
  }
  msupplyUserIds
  nextDueDatetime
  lastRunDatetime
}
    `;
export const VersionRowFragmentDoc = gql`
    fragment VersionRow on VersionNode {
  id
  version
  createdAt
  note
  data
  userName
}
    `;
export const NotificationConfigsDocument = gql`
    query NotificationConfigs($filter: NotificationConfigFilterInput, $page: PaginationInput, $sort: [NotificationConfigSortInput!]) {
  notificationConfigs(filter: $filter, page: $page, sort: $sort) {
    ... on NotificationConfigConnector {
      totalCount
      nodes {
        ...NotificationConfigRow
      }
    }
  }
}
    ${NotificationConfigRowFragmentDoc}`;
export const CreateNotificationConfigDocument = gql`
    mutation createNotificationConfig($input: CreateNotificationConfigInput!) {
  createNotificationConfig(input: $input) {
    ... on NotificationConfigNode {
      ...NotificationConfigRow
    }
  }
}
    ${NotificationConfigRowFragmentDoc}`;
export const UpdateNotificationConfigDocument = gql`
    mutation updateNotificationConfig($input: UpdateNotificationConfigInput!) {
  updateNotificationConfig(input: $input) {
    ... on NotificationConfigNode {
      ...NotificationConfigRow
    }
  }
}
    ${NotificationConfigRowFragmentDoc}`;
export const DeleteNotificationConfigDocument = gql`
    mutation deleteNotificationConfig($id: String!) {
  deleteNotificationConfig(id: $id) {
    ... on DeleteResponse {
      id
    }
  }
}
    `;
export const DuplicateNotificationConfigDocument = gql`
    mutation duplicateNotificationConfig($input: DuplicateNotificationConfigInput!) {
  duplicateNotificationConfig(input: $input) {
    ... on NotificationConfigNode {
      ...NotificationConfigRow
    }
  }
}
    ${NotificationConfigRowFragmentDoc}`;
export const RunSqlQueryWithParametersDocument = gql`
    query runSqlQueryWithParameters($sqlQuery: String, $params: String) {
  runSqlQueryWithParameters(sqlQuery: $sqlQuery, parameters: $params) {
    ... on QueryResultNode {
      queryError
      query
      results
    }
  }
}
    `;
export const PreviewScheduledNotificationDocument = gql`
    query PreviewScheduledNotification($draft: ScheduledNotificationDraftInput!) {
  previewScheduledNotification(draft: $draft) {
    messages {
      subject
      body
      recipients {
        name
        toAddress
      }
    }
    tables {
      name
      title
      filters
      rows
    }
    attachmentFileName
    attachmentBase64
    error
  }
}
    `;
export const SendTestScheduledNotificationDocument = gql`
    mutation SendTestScheduledNotification($draft: ScheduledNotificationDraftInput!) {
  sendTestScheduledNotification(draft: $draft) {
    sentTo
    emailCount
  }
}
    `;
export const ReportVersionsDocument = gql`
    query reportVersions($id: String!) {
  reportVersions(id: $id) {
    ...VersionRow
  }
}
    ${VersionRowFragmentDoc}`;
export const RestoreReportVersionDocument = gql`
    mutation restoreReportVersion($versionId: String!) {
  restoreReportVersion(versionId: $versionId) {
    ... on NotificationConfigNode {
      ...NotificationConfigRow
    }
  }
}
    ${NotificationConfigRowFragmentDoc}`;

export type SdkFunctionWrapper = <T>(action: (requestHeaders?:Record<string, string>) => Promise<T>, operationName: string, operationType?: string) => Promise<T>;


const defaultWrapper: SdkFunctionWrapper = (action, _operationName, _operationType) => action();

export function getSdk(client: GraphQLClient, withWrapper: SdkFunctionWrapper = defaultWrapper) {
  return {
    NotificationConfigs(variables?: NotificationConfigsQueryVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<NotificationConfigsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<NotificationConfigsQuery>(NotificationConfigsDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'NotificationConfigs', 'query');
    },
    createNotificationConfig(variables: CreateNotificationConfigMutationVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<CreateNotificationConfigMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<CreateNotificationConfigMutation>(CreateNotificationConfigDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'createNotificationConfig', 'mutation');
    },
    updateNotificationConfig(variables: UpdateNotificationConfigMutationVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<UpdateNotificationConfigMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<UpdateNotificationConfigMutation>(UpdateNotificationConfigDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'updateNotificationConfig', 'mutation');
    },
    deleteNotificationConfig(variables: DeleteNotificationConfigMutationVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<DeleteNotificationConfigMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<DeleteNotificationConfigMutation>(DeleteNotificationConfigDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'deleteNotificationConfig', 'mutation');
    },
    duplicateNotificationConfig(variables: DuplicateNotificationConfigMutationVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<DuplicateNotificationConfigMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<DuplicateNotificationConfigMutation>(DuplicateNotificationConfigDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'duplicateNotificationConfig', 'mutation');
    },
    runSqlQueryWithParameters(variables?: RunSqlQueryWithParametersQueryVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<RunSqlQueryWithParametersQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<RunSqlQueryWithParametersQuery>(RunSqlQueryWithParametersDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'runSqlQueryWithParameters', 'query');
    },
    PreviewScheduledNotification(variables: PreviewScheduledNotificationQueryVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<PreviewScheduledNotificationQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<PreviewScheduledNotificationQuery>(PreviewScheduledNotificationDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'PreviewScheduledNotification', 'query');
    },
    SendTestScheduledNotification(variables: SendTestScheduledNotificationMutationVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<SendTestScheduledNotificationMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<SendTestScheduledNotificationMutation>(SendTestScheduledNotificationDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'SendTestScheduledNotification', 'mutation');
    },
    reportVersions(variables: ReportVersionsQueryVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<ReportVersionsQuery> {
      return withWrapper((wrappedRequestHeaders) => client.request<ReportVersionsQuery>(ReportVersionsDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'reportVersions', 'query');
    },
    restoreReportVersion(variables: RestoreReportVersionMutationVariables, requestHeaders?: Dom.RequestInit["headers"]): Promise<RestoreReportVersionMutation> {
      return withWrapper((wrappedRequestHeaders) => client.request<RestoreReportVersionMutation>(RestoreReportVersionDocument, variables, {...requestHeaders, ...wrappedRequestHeaders}), 'restoreReportVersion', 'mutation');
    }
  };
}
export type Sdk = ReturnType<typeof getSdk>;