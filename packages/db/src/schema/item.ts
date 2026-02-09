import { sqliteTable, text, integer } from "drizzle-orm/sqlite-core"

export const item = sqliteTable("item", {
  id: integer("id").primaryKey({ autoIncrement: true }),
  title: text("title").notNull(),
  createdAt: text("created_at").notNull().$defaultFn(() => new Date().toISOString()),
  updatedAt: text("updated_at").notNull().$defaultFn(() => new Date().toISOString()),
})

export type Item = typeof item.$inferSelect
export type NewItem = typeof item.$inferInsert
