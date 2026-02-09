import { z } from "zod"

export const ItemSchema = z.object({
  id: z.number().int().positive(),
  title: z.string().min(1).max(255),
  createdAt: z.string(),
  updatedAt: z.string(),
})

export const CreateItemInputSchema = z.object({
  title: z.string().min(1).max(255),
})

export const UpdateItemInputSchema = z.object({
  id: z.number().int().positive(),
  title: z.string().min(1).max(255).optional(),
})

export const GetItemInputSchema = z.object({
  id: z.number().int().positive(),
})

export const DeleteItemInputSchema = z.object({
  id: z.number().int().positive(),
})

export const ItemListOutputSchema = z.array(ItemSchema)

export const DeleteItemOutputSchema = z.object({
  success: z.boolean(),
})
