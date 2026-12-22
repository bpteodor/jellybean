import {
  createRouter,
  createWebHashHistory,
  type RouteLocationNormalized,
  type RouteRecordRaw,
  type Router,
} from 'vue-router'
import { useVmsStore } from '../stores/vms'
import HomeView from '../views/HomeView.vue'
import HostView from '../views/HostView.vue'
import LibraryDebugView from '../views/LibraryDebugView.vue'
import VmDetailView from '../views/VmDetailView.vue'

export const routes: RouteRecordRaw[] = [
  { path: '/', name: 'home', component: HomeView },
  { path: '/vm/:id', name: 'vm', component: VmDetailView, props: true },
  { path: '/library', name: 'library', component: LibraryDebugView },
  { path: '/host', name: 'host', component: HostView },
]

// The component gallery exists only in development builds.
if (import.meta.env.DEV) {
  routes.push({
    path: '/gallery',
    name: 'gallery',
    component: () => import('../views/GalleryView.vue'),
  })
}

export default createRouter({
  // Hash history works with Tauri's custom protocol without server rewrites.
  history: createWebHashHistory(),
  routes,
})

/** The VM id in a `/vm/:id` location, else null. */
export function vmIdOf(route: RouteLocationNormalized): string | null {
  const id = route.params.id
  return route.name === 'vm' && typeof id === 'string' ? id : null
}

/** Keeps the `vms` store's `selectedId` equal to the VM in the route. Call once per router. */
export function syncSelection(router: Router) {
  router.afterEach((to) => useVmsStore().setSelected(vmIdOf(to)))
}
