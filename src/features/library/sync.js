'use strict';

import { api } from '../../api/client.js';
import { S } from '../../core/state.js';

export async function syncCloudState() {
  const tasks = [];
  if (api.playtimeSync) {
    tasks.push(api.playtimeSync().catch(() => null));
  }
  if (api.librarySync) {
    tasks.push(
      api.librarySync()
        .then((result) => {
          if (result && result.state) S.state = result.state;
          return result;
        })
        .catch(() => null)
    );
  }
  return Promise.all(tasks);
}
