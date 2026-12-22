export type Post = {
  id: number;
  title: string;
};

export type PostsPage = {
  posts: Post[];
  hasMore: boolean;
};

const POSTS_URL = 'https://api.example.com/posts';

export async function fetchPostsPage(page: number): Promise<PostsPage> {
  const response = await fetch(`${POSTS_URL}?page=${page}`);
  if (!response.ok) {
    throw new Error(`Request failed with status ${response.status}`);
  }
  const data = (await response.json()) as PostsPage;
  return { posts: data.posts ?? [], hasMore: Boolean(data.hasMore) };
}
