import React from 'react';
import { Routes, Route } from '@notify-frontend/common';
import { AppRoute } from '@notify-frontend/config';
import { DetailEdit, ListView } from '../NotificationQueries';
import { FiltersPage } from '../Filters/FiltersPage';

const NotificationQueryService = () => {
  return (
    <Routes>
      <Route path="/" element={<ListView />} />
      <Route path={`/${AppRoute.Filters}`} element={<FiltersPage />} />
      <Route path={`/:id`} element={<DetailEdit />} />
    </Routes>
  );
};

export default NotificationQueryService;
