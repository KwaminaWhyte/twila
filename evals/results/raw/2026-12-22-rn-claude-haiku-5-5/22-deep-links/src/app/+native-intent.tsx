// Filters incoming links before expo-router navigates.
// Returning null tells expo-router to ignore the link, so the current screen stays as it is.

const SHOP_SCHEME = 'shop://';

// Allowed paths (relative, no leading or trailing slash).
const ALLOWED_PATHS = [/^product\/[^/]+$/, /^cart$/];

export function redirectSystemPath({ path }: { path: string; initial: boolean }): string | null {
  let rest: string;

  if (path.startsWith(SHOP_SCHEME)) {
    rest = path.slice(SHOP_SCHEME.length);
  } else if (/^[a-z][a-z0-9+.-]*:/i.test(path)) {
    // A link from some other scheme.
    return null;
  } else {
    // Already an in-app path such as "/cart".
    rest = path;
  }

  // Drop any query or fragment, then surrounding slashes.
  rest = rest.split(/[?#]/)[0].replace(/^\/+|\/+$/g, '');

  if (!ALLOWED_PATHS.some((pattern) => pattern.test(rest))) {
    return null;
  }

  return `/${rest}`;
}
