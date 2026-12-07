import {
  queryOptions,
  useMutation,
  useQueryClient,
} from "@tanstack/react-query";

import { apiFetch } from "@/lib/api";

export type TicketStatus =
  | "todo"
  | "in_progress"
  | "in_review"
  | "done"
  | "canceled";

export type TicketPriority = "low" | "medium" | "high" | "urgent";

export interface TicketSummary {
  id: string;
  number: number;
  key: string;
  title: string;
  status: TicketStatus;
  priority: TicketPriority;
  workstream_id: string | null;
  file_path: string;
  created_at: string;
  updated_at: string;
}

export interface Ticket extends TicketSummary {
  description_md: string;
}

export interface ListTicketsFilter {
  status?: TicketStatus;
  workstream_id?: string;
}

export interface CreateTicketRequest {
  title: string;
  description_md?: string;
  status?: TicketStatus;
  priority?: TicketPriority;
  workstream_id?: string | null;
}

export interface UpdateTicketRequest {
  title?: string;
  description_md?: string;
  status?: TicketStatus;
  priority?: TicketPriority;
  workstream_id?: string | null;
}

export const ticketsQueryKey = ["tickets"] as const;

export function ticketQueryKey(ticketId: string) {
  return ["tickets", ticketId] as const;
}

export function listTickets(
  filter?: ListTicketsFilter
): Promise<TicketSummary[]> {
  const params = new URLSearchParams();
  if (filter?.status) {
    params.set("status", filter.status);
  }
  if (filter?.workstream_id) {
    params.set("workstream_id", filter.workstream_id);
  }
  const query = params.toString();
  return apiFetch<TicketSummary[]>(query ? `/tickets?${query}` : "/tickets");
}

export function getTicket(ticketId: string): Promise<Ticket> {
  return apiFetch<Ticket>(`/tickets/${encodeURIComponent(ticketId)}`);
}

export function createTicket(input: CreateTicketRequest): Promise<Ticket> {
  return apiFetch<Ticket>("/tickets", {
    method: "POST",
    body: JSON.stringify(input),
  });
}

export function updateTicket(
  ticketId: string,
  input: UpdateTicketRequest
): Promise<Ticket> {
  return apiFetch<Ticket>(`/tickets/${encodeURIComponent(ticketId)}`, {
    method: "PATCH",
    body: JSON.stringify(input),
  });
}

export function deleteTicket(ticketId: string): Promise<void> {
  return apiFetch<void>(`/tickets/${encodeURIComponent(ticketId)}`, {
    method: "DELETE",
  });
}

export function ticketsQueryOptions(filter?: ListTicketsFilter) {
  return queryOptions({
    queryKey: [
      ...ticketsQueryKey,
      filter?.status ?? "all",
      filter?.workstream_id ?? "all",
    ] as const,
    queryFn: () => listTickets(filter),
  });
}

export function ticketQueryOptions(ticketId: string) {
  return queryOptions({
    queryKey: ticketQueryKey(ticketId),
    queryFn: () => getTicket(ticketId),
  });
}

export function useCreateTicketMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: createTicket,
    onSuccess: async (created) => {
      queryClient.setQueryData(ticketQueryKey(created.id), created);
      await queryClient.invalidateQueries({ queryKey: ticketsQueryKey });
    },
  });
}

export function useUpdateTicketMutation(ticketId: string) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (input: UpdateTicketRequest) => updateTicket(ticketId, input),
    onSuccess: async (updated) => {
      queryClient.setQueryData(ticketQueryKey(ticketId), updated);
      await queryClient.invalidateQueries({ queryKey: ticketsQueryKey });
    },
  });
}

export function useDeleteTicketMutation() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: deleteTicket,
    onSuccess: async (_data, deletedId) => {
      queryClient.removeQueries({ queryKey: ticketQueryKey(deletedId) });
      await queryClient.invalidateQueries({ queryKey: ticketsQueryKey });
    },
  });
}
