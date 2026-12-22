import { useEffect, useRef, useState } from 'react';
import {
  ActivityIndicator,
  FlatList,
  Pressable,
  StyleSheet,
  Text,
  View,
} from 'react-native';

import { fetchPostsPage, Post, PostsPage } from '../api/posts';

export function Posts() {
  const [posts, setPosts] = useState<Post[]>([]);
  const [page, setPage] = useState(1);
  const [hasMore, setHasMore] = useState(true);
  const [loading, setLoading] = useState(true); // true until the first page arrives
  const [error, setError] = useState<string | null>(null);
  const loadingRef = useRef(false);

  // Initial load of page 1. State is only updated after the request resolves.
  useEffect(() => {
    let ignore = false;
    loadingRef.current = true;
    fetchPostsPage(1)
      .then((result) => {
        if (ignore) return;
        setPosts(result.posts);
        setPage(1);
        setHasMore(result.hasMore);
        setError(null);
      })
      .catch((e: unknown) => {
        if (ignore) return;
        setError(e instanceof Error ? e.message : 'Something went wrong');
      })
      .finally(() => {
        if (ignore) return;
        loadingRef.current = false;
        setLoading(false);
      });
    return () => {
      ignore = true;
    };
  }, []);

  // Triggered by the user: fetches the page after the last one loaded and appends it.
  // If nothing has loaded yet (e.g. page 1 failed), it retries page 1 instead.
  const handleLoadMore = async () => {
    if (!hasMore || loadingRef.current) return;
    const nextPage = posts.length === 0 ? 1 : page + 1;

    loadingRef.current = true;
    setLoading(true);
    setError(null);
    try {
      const result: PostsPage = await fetchPostsPage(nextPage);
      setPosts((prev) =>
        nextPage === 1 ? result.posts : [...prev, ...result.posts],
      );
      setPage(nextPage);
      setHasMore(result.hasMore);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Something went wrong');
    } finally {
      loadingRef.current = false;
      setLoading(false);
    }
  };

  const renderFooter = () => {
    if (posts.length === 0 && loading) {
      return <ActivityIndicator style={styles.spinner} />;
    }

    return (
      <View style={styles.footer}>
        {error && <Text style={styles.error}>{error}</Text>}
        {hasMore ? (
          <Pressable
            onPress={handleLoadMore}
            disabled={loading}
            style={({ pressed }) => [
              styles.button,
              (pressed || loading) && styles.pressed,
            ]}
          >
            <Text style={styles.buttonText}>Load more</Text>
          </Pressable>
        ) : (
          <Text style={styles.endText}>{"That's everything"}</Text>
        )}
        {loading && posts.length > 0 && <ActivityIndicator />}
      </View>
    );
  };

  return (
    <FlatList
      data={posts}
      keyExtractor={(item) => String(item.id)}
      renderItem={({ item }) => (
        <View style={styles.row}>
          <Text style={styles.title}>{item.title}</Text>
        </View>
      )}
      ListFooterComponent={renderFooter}
      contentContainerStyle={styles.content}
      style={styles.list}
    />
  );
}

const styles = StyleSheet.create({
  list: {
    flex: 1,
    backgroundColor: '#fff',
  },
  content: {
    paddingTop: 8,
    paddingBottom: 40,
  },
  row: {
    paddingHorizontal: 20,
    paddingVertical: 14,
    borderBottomWidth: StyleSheet.hairlineWidth,
    borderBottomColor: '#ddd',
  },
  title: {
    fontSize: 16,
    color: '#111',
  },
  spinner: {
    marginTop: 40,
  },
  footer: {
    alignItems: 'center',
    paddingHorizontal: 20,
    paddingTop: 20,
    gap: 12,
  },
  button: {
    minWidth: 160,
    paddingVertical: 12,
    paddingHorizontal: 24,
    borderRadius: 8,
    backgroundColor: '#2563eb',
    alignItems: 'center',
  },
  pressed: {
    opacity: 0.7,
  },
  buttonText: {
    color: '#fff',
    fontSize: 16,
    fontWeight: '600',
  },
  endText: {
    color: '#666',
    fontSize: 14,
  },
  error: {
    color: '#b91c1c',
    fontSize: 14,
  },
});
